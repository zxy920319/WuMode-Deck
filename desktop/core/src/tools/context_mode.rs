//! A mode is scoped to one purpose and an already-authorized adapter.
//! The digest covers the exact UTF-8 material, not a reserialized JSON tree.
use super::Tool;
use crate::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Binding {
    pub mode: String,
    key: String,
    version: String,
    digest: String,
    compiled: bool,
    category: String,
}
pub(crate) fn codex_version() -> Option<&'static str> {
    Tool::Codex.profile().map(|p| p.0)
}
impl Binding {
    pub fn check(&self, purpose: &str, tool: &str, version: &str, material: &str) -> Result<()> {
        let category = match (purpose, tool, self.mode.as_str()) {
            ("review", "local" | "codex", "clean") if material.len() <= 6000 => "brief",
            ("review", "local" | "codex", "native" | "normal") => "ticket",
            ("develop", "codex", "normal") => "requirements",
            ("develop", "codex", "native") => "goal",
            _ => return Err("unsupported context mode".into()),
        };
        if self.key != format!("{purpose}.{tool}.{}", self.mode)
            || self.version != version
            || version.is_empty()
            || self.compiled != (self.mode == "normal")
            || self.category != category
            || material.trim().is_empty()
            || material.len() > 56000
            || self.digest != format!("{:x}", Sha256::digest(material.as_bytes()))
        {
            return Err("context binding changed".into());
        }
        Ok(())
    }
}

// The first turn selects fields, never tools or arbitrary lookup expressions.
pub(crate) const FIELDS: [&str; 4] = ["Description", "Scope", "out_of_scope", "Acceptance"];
pub(crate) fn select(ticket: &Value, reply: &str) -> Result<(Value, Value)> {
    crate::unique::check(reply.as_bytes()).map_err(|_| "ambiguous context selection")?;
    let request: Value = serde_json::from_str(reply)?;
    let reads = request["read"].as_array().ok_or("missing read list")?;
    if request.as_object().is_none_or(|o| o.len() != 1) || reads.len() > 4 {
        return Err("invalid context selection".into());
    }
    let mut result = json!({"Title":ticket["Title"]});
    for field in reads {
        let name = field.as_str().ok_or("invalid field")?;
        if !FIELDS.contains(&name) || result.get(name).is_some() {
            return Err("unavailable field".into());
        }
        result[name] = ticket["Definition"][name].clone();
    }
    Ok((result, json!(reads)))
}
// Model-selected development reads are served by the coordinator from
// the checked snapshot. No shell, Client credential or write operation.
pub(crate) fn development_read(
    context: &Value,
    text: &str,
) -> Result<Option<(String, Vec<String>)>> {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return Ok(None);
    };
    if v["state"] != "read" {
        return Ok(None);
    }
    crate::unique::check(text.as_bytes()).map_err(|_| "ambiguous context read")?;
    let fields = v["read"].as_array().ok_or("missing read fields")?;
    if fields.is_empty() || fields.len() > 5 || v.as_object().is_none_or(|o| o.len() != 2) {
        return Err("invalid context read".into());
    }
    let mut result = json!({});
    let mut reads = Vec::new();
    for field in fields {
        let name = field.as_str().ok_or("invalid field")?;
        if result.get(name).is_some() {
            return Err("duplicate read".into());
        }
        let data = match name {
            "ticket" => &context["ticket"]["definition"],
            "instruction" => &context["instruction"]["body"],
            "specs" | "ancestors" | "dependencies" => &context[name],
            _ => return Err("unsupported context read".into()),
        };
        if data.is_null() {
            return Err("missing material".into());
        }
        reads.push(name.to_owned());
        result[name] = data.clone();
    }
    let input = format!(
        "当前快照的只读材料，工单操作和交付仍由 Deck 负责。继续原任务，保持 JSON 格式。\n{result}"
    );
    if input.len() > 65536 {
        return Err("context budget".into());
    }
    Ok(Some((input, reads)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_mode_native_development_data_only() -> Result<()> {
        let context = json!({"ticket":{"definition":{"goal":"marker"}},"instruction":{"body":"policy"},"secret":"no"});
        let (input, reads) =
            development_read(&context, r#"{"state":"read","read":["instruction"]}"#)?.unwrap();
        assert_eq!(reads, ["instruction"]);
        assert!(input.contains("policy") && !input.contains("marker") && !input.contains("secret"));
        assert!(development_read(&context, r#"{"state":"read","read":["claim"]}"#).is_err());
        assert!(development_read(&context, r#"{"state":"done"}"#)?.is_none());
        Ok(())
    }
    #[test]
    fn context_mode_never_changes_on_resume() {
        let mut b = Binding {
            mode: "native".into(),
            key: "develop.codex.native".into(),
            version: "v1".into(),
            digest: format!("{:x}", Sha256::digest(b"goal")),
            compiled: false,
            category: "goal".into(),
        };
        assert!(b.check("develop", "codex", "v1", "goal").is_ok());
        assert!(b.check("develop", "codex", "v2", "goal").is_err());
        assert!(b.check("develop", "codex", "v1", "goal + history").is_err());
        b.mode = "clean".into();
        assert!(b.check("develop", "codex", "v1", "goal").is_err());
    }
    #[test]
    fn context_mode_reads_only_requested_fields() -> Result<()> {
        let t = json!({"Title":"goal","Definition":{"Description":"marker","Scope":["ok"]}});
        let (body, reads) = select(&t, r#"{"read":["Scope"]}"#)?;
        assert_eq!(body, json!({"Title":"goal","Scope":["ok"]}));
        assert_eq!(reads, json!(["Scope"]));
        for input in [
            r#"{"read":["Memory"]}"#,
            r#"{"read":["Scope","Scope"]}"#,
            r#"{"read":[],"claim":true}"#,
        ] {
            assert!(select(&t, input).is_err())
        }
        Ok(())
    }
}
