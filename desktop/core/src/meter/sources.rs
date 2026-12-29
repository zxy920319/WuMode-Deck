//! Observations describe the selected snapshot, never a permanent capability.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn input(row: &Value, basis: &str) -> Option<(u64, u64)> {
    let read = row["cached"].as_u64()?;
    let input = row["input"].as_u64()?;
    let gross = match basis {
        "included" => input,
        "separate" => input.checked_add(read)?,
        _ => return None,
    };
    (gross < 1 << 53 && read <= gross).then_some((gross, read))
}

pub(super) fn snapshot(s: &Value) -> Value {
    let mut seen = BTreeSet::new();
    let mut models = BTreeMap::<&str, (usize, usize, u64)>::new();
    let mut responses = 0;
    let mut cumulative = 0;
    let mut timed = 0;
    for r in s["rows"].as_array().into_iter().flatten() {
        let Some(id) = r["id"].as_str().filter(|v| !v.is_empty()) else {
            continue;
        };
        if !seen.insert(id) {
            continue;
        }
        let entry = models
            .entry(r["model"].as_str().unwrap_or("未知"))
            .or_default();
        entry.0 += 1;
        if let Some(t) = r["total"].as_u64() {
            entry.1 += 1;
            entry.2 = entry.2.saturating_add(t);
        }
        responses += usize::from(r["usage_basis"] == "response");
        cumulative += usize::from(matches!(
            r["usage_basis"].as_str(),
            Some("cumulative" | "opening")
        ));
        timed += usize::from(turns::millis(&r["at"]).is_some());
    }
    let models=models.into_iter().map(|(model,(count,known,t))|json!({"model":model,"rows":count,"known":known,"total":(known>0 && t<1<<53).then_some(t)})).collect::<Vec<_>>();
    json!({"agent":"Codex","format":"token_count","version":s["_state"]["cli_version"],"at":s["_state"]["last_event"],"responses":responses,"cumulative":cumulative,"timed":timed,"models":models,"input":"included","write":null,"children":null,"control":false})
}

// Only a local command candidate. Do not execute it, or inspect provider homes.
fn candidate(tool: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&path).take(256) {
        if !dir.is_absolute()
            || !matches!(dir.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_)))
        {
            continue;
        }
        let Ok(_pins) = crate::scan::local_directory(&dir) else {
            continue;
        };
        if ["exe", "cmd", "bat", "ps1"].iter().any(|e| {
            std::fs::symlink_metadata(dir.join(format!("{tool}.{e}")))
                .is_ok_and(|m| m.is_file() && !m.is_symlink())
        }) {
            return true;
        }
    }
    false
}
pub(super) fn availability() -> Value {
    let checked = time::OffsetDateTime::now_utc().unix_timestamp();
    let rows=["codex","claude","dsh","agy","gemini","cursor","codebuddy","grok","opencode","ollama"].map(|tool|{
        let version=crate::tools::ALL.into_iter().chain([crate::tools::Tool::Grok]).find(|t|t.name()==tool).and_then(|t|{
            let version=t.profile()?.0;
            crate::tools::package::Package::verify(t).ok()?;
            Some(version)
        });
        let status=if version.is_none()&&!candidate(tool){"未找到可核验安装"}else if tool=="codex"{"需选择会话"}else if tool=="dsh"{"需选择会话"}else{"未授权计量"};
        json!({"tool":tool,"status":status,"checked":checked,"version":version,"unit":if matches!(tool, "codex"|"dsh"){Some("Token")}else{None::<&str>},"control":false})
    });
    json!(rows)
}

#[test]
fn equivalent_cache_semantics_and_duplicate_observers() {
    let split = json!({"input":20,"cached":80,"write":30});
    assert_eq!(input(&split, "separate"), Some((100, 80)));
    assert_eq!(
        input(&split, "separate"),
        input(&json!({"input":100,"cached":80}), "included")
    );
    assert_eq!(input(&split, "unknown"), None);
    assert_eq!(input(&split, "included"), None);
    let r = json!({"id":"request","model":"demo","usage_basis":"response","total":100});
    let v =
        snapshot(&json!({"rows":[r,r,{"id":"other","model":"demo","total":null},{"total":999}]}));
    assert_eq!(
        v["models"][0],
        json!({"model":"demo","rows":2,"known":1,"total":100})
    );
    assert_eq!(v["responses"], 1);
    assert!(v["children"].is_null());
}
