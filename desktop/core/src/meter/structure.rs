//! Match acknowledged declaration replacements to a still-present Git change.
//! No identifier, patch text or path is stored in the meter.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, path::Path};

pub(crate) fn file_id(session: &str, path: &Path) -> Option<String> {
    if !path.is_absolute()
        || !path.components().any(|c| {
            matches!(
                c.as_os_str().to_str(),
                Some("models" | "model" | "entities" | "schema")
            )
        })
        || !matches!(
            path.extension()?.to_str()?,
            "rs" | "ts" | "py" | "java" | "cs" | "go" | "sql"
        )
    {
        return None;
    }
    let path = path
        .to_str()?
        .trim_start_matches(r"\\?\")
        .replace('/', "\\")
        .to_lowercase();
    Some(format!(
        "{:x}",
        Sha256::digest(json!([session, path]).to_string())
    ))
}
fn declaration(line: &str) -> Option<(&str, &str)> {
    let mut parts = line.split_ascii_whitespace().peekable();
    while matches!(
        parts.peek(),
        Some(&("pub" | "export" | "public" | "internal" | "abstract" | "final"))
    ) {
        parts.next();
    }
    let kind = parts.next()?;
    let name = match kind {
        "class" | "struct" | "interface" | "record" | "enum" => parts.next()?,
        "CREATE" if parts.next()? == "TABLE" => parts.next()?,
        "type" => {
            let n = parts.next()?;
            if parts.next()? != "struct" {
                return None;
            }
            n
        }
        _ => return None,
    };
    let id = name
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()?;
    (!id.is_empty()).then_some((kind, id))
}
pub(crate) fn signature(file: &str, diff: &str) -> Option<String> {
    let mut before = BTreeSet::new();
    let mut after = BTreeSet::new();
    for line in diff.lines() {
        if let Some(d) = line.strip_prefix('-').and_then(declaration) {
            before.insert(d);
        }
        if let Some(d) = line.strip_prefix('+').and_then(declaration) {
            after.insert(d);
        }
    }
    let removed = before
        .difference(&after)
        .map(|d| d.0)
        .collect::<BTreeSet<_>>();
    if !after.difference(&before).any(|d| removed.contains(d.0)) {
        return None;
    }
    Some(format!(
        "{:x}",
        Sha256::digest(json!([file, before, after]).to_string())
    ))
}
pub(super) fn patches(session: &str, p: &Value, at: i64, call: &str) -> Vec<Value> {
    p["changes"]
        .as_object()
        .into_iter()
        .flatten()
        .take(64)
        .filter_map(|(name, change)| {
            if change["type"] != "update" || !change["move_path"].is_null() {
                return None;
            }
            let file = file_id(session, Path::new(name))?;
            let proof = signature(&file, change["unified_diff"].as_str()?)?;
            Some(json!({"kind":"model_change","file":file,"proof":proof,"at":at,"event":call}))
        })
        .collect()
}
