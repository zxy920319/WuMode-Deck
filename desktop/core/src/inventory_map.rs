//! Aggregate a single published checkpoint. No live directory enumeration.
use super::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn classify(
    filter: &str,
    path: &str,
    category: &str,
    parent: &ParentFacts,
) -> Option<&'static str> {
    let model = category.starts_with("model");
    let cache = matches!(parent.hit, Some(("cache", _, _))) || category == "temporary";
    let project = parent.project.is_some() && !cache && !model;
    let extension = || {
        path.rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default()
    };
    match filter {
        "all" => Some(if model {
            "models"
        } else if cache {
            "cache"
        } else if project {
            "projects"
        } else {
            "other"
        }),
        "models" if model => Some(match extension().as_str() {
            "gguf" => "gguf",
            "safetensors" => "safetensors",
            "onnx" => "onnx",
            _ => "other",
        }),
        "projects" if project => {
            let test = path.split('\\').any(|p| {
                matches!(
                    p.to_ascii_lowercase().as_str(),
                    "tests" | "test" | "__tests__" | "spec"
                )
            });
            Some(if test {
                "tests"
            } else {
                match extension().as_str() {
                    "md" | "mdx" | "rst" | "pdf" | "docx" | "txt" => "docs",
                    "jpg" | "jpeg" | "gif" | "png" | "webp" | "svg" | "ico" | "woff" | "woff2"
                    | "ttf" | "mp4" | "mp3" | "wav" => "assets",
                    _ => "source",
                }
            })
        }
        _ => None,
    }
}

pub fn inventory_map(
    dir: &Path,
    id: i64,
    filter: &str,
    group: Option<&str>,
    offset: u64,
) -> Result<Value> {
    if id <= 0 || !matches!(filter, "all" | "models" | "projects") {
        return Err("invalid scope".into());
    }
    let multi = store::ranges(dir, id)?.len() > 1;
    // Counts describe the entire run. Never infer the sizes of paths the
    // scanner did not read or charge the same gap to each filtered subset.
    let limits = if group.is_none() && filter == "all" {
        Some(store::control(dir)?.query_row(
            "SELECT status,excluded,links,offline,errors FROM scans WHERE id=?",
            [id],
            |r| {
                Ok(json!({
                    "status":r.get::<_,String>(0)?,
                    "excluded":r.get::<_,u64>(1)?,
                    "links":r.get::<_,u64>(2)?,
                    "offline":r.get::<_,u64>(3)?,
                    "errors":r.get::<_,u64>(4)?
                }))
            },
        )?)
    } else {
        None
    };
    store::browse(dir, id, true, |tx| {
        let mut projects = project_markers(tx, id)?;
        let mut markers=tx.prepare("SELECT parent FROM discovery_markers WHERE run=? AND kind IN ('Git 仓库','Git 工作树或子模块') LIMIT 16001")?;
        for entry in markers.query_map([id], |r| r.get::<_, String>(0))? {
            projects.insert(entry?);
        }
        let mut coverage = crate::cleanup::coverage::Coverage::default();
        let mut totals = BTreeMap::new();
        let mut members = vec![];
        let mut query = tx.prepare(if group.is_none() {
            "SELECT e.path,e.bytes,e.category,e.allocated,l.advice,length(e.digest) IS 32
             FROM entries e LEFT JOIN locations l ON l.run=e.run AND l.entry=e.rowid
             WHERE e.run=? ORDER BY e.path"
        } else {
            "SELECT path,bytes,category FROM entries WHERE run=? ORDER BY bytes DESC,path"
        })?;
        let mut rows = query.query([id])?;
        let mut last = None;
        while let Some(row) = rows.next()? {
            let path = row.get_ref(0)?.as_str()?;
            let parent = path.rsplit_once('\\').map_or("", |x| x.0);
            if last
                .as_ref()
                .is_none_or(|v: &ParentFacts| v.parent != parent)
            {
                last = Some(parent_facts(parent, &projects, multi));
            }
            let Some(key) = classify(
                filter,
                path,
                row.get_ref(2)?.as_str()?,
                last.as_ref().unwrap(),
            ) else {
                continue;
            };
            let bytes: u64 = row.get(1)?;
            if group.is_none() {
                coverage.snapshot(
                    row.get_ref(4)?.as_str_or_null()?,
                    row.get(5)?,
                    bytes,
                    row.get(3)?,
                );
            }
            let pair = totals.entry(key).or_insert((0u64, 0u64));
            if group == Some(key) && pair.0 >= offset && members.len() < 50 {
                members.push(json!({"path":path,"bytes":bytes}));
            }
            pair.0 += 1;
            pair.1 = pair.1.saturating_add(bytes);
        }
        let mut groups = totals.into_iter().collect::<Vec<_>>();
        groups.sort_by_key(|(_, (_, bytes))| std::cmp::Reverse(*bytes));
        let groups = groups
            .into_iter()
            .map(|(key, (count, bytes))| json!({"key":key,"count":count,"bytes":bytes}))
            .collect::<Vec<_>>();
        Ok(json!({"id":id,"groups":groups,"rows":members,
           "coverage":group.is_none().then(||json!({"total":coverage.total(),"snapshot":coverage,"limits":limits}))}))
    })
}
