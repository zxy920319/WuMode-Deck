//! Per-observation, process-local history. No config, PATH or command is saved.
use super::*;
use std::sync::LazyLock;
type History = HashMap<[u8; 32], (String, u64)>;
static HISTORY: LazyLock<Mutex<History>> = LazyLock::new(Default::default);

#[derive(Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Inventory {
    skill: Option<bool>,
    mcp: Option<bool>,
    plugin: Option<bool>,
    hook: Option<bool>,
}
fn target(tool: &str) -> Option<String> {
    if tool == "other" {
        return None;
    }
    for path in std::env::split_paths(&std::env::var_os("PATH")?).take(256) {
        if !matches!(path.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_)))
            || !path.is_absolute()
        {
            continue;
        }
        let Ok(_pins) = crate::scan::local_directory(&path) else {
            continue;
        };
        for ext in ["com", "exe", "bat", "cmd"] {
            let file = path.join(format!("{tool}.{ext}"));
            if std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file() && !m.is_symlink()) {
                return Some(format!(
                    "{:x}",
                    Sha256::digest(file.as_os_str().as_encoded_bytes())
                ));
            }
        }
    }
    None
}

struct Report<'a> {
    history: &'a mut History,
    scope: Value,
    now: u64,
    items: Vec<Value>,
}
impl Report<'_> {
    fn record(&mut self, kind: &str, instance: &str, fact: Option<&str>, good: bool) {
        let key: [u8; 32] = Sha256::digest(json!([self.scope, kind, instance]).to_string()).into();
        let prior = self.history.get(&key);
        let show = |s: &str| {
            if kind == "path" {
                "已定位".to_owned()
            } else {
                s.to_owned()
            }
        };
        let changed = prior.zip(fact).map(|((v, _), f)| v != f);
        self.items.push(json!({"kind":kind,"instance":instance,"previous":prior.map(|p|show(&p.0)),
           "baseline":prior.map(|p|p.1),"current":fact.map(show),"changed":changed,"at":self.now,
           "check":if matches!(kind,"events"|"hook"|"cursor"){"HOOK_WORKING"}else{"TOOL_APPROVED"}}));
        if good
            && let Some(s) = fact
            && prior.is_none_or(|p| p.1 <= self.now)
        {
            self.history.insert(key, (s.into(), self.now));
        }
    }
    fn inventory(&mut self, i: &Inventory) {
        for (k, v) in [
            ("skill", i.skill),
            ("mcp", i.mcp),
            ("plugin", i.plugin),
            ("hook", i.hook),
        ] {
            self.record(
                k,
                "",
                v.map(|b| if b { "启用" } else { "缺少或禁用" }),
                v == Some(true),
            );
        }
    }
}
pub(super) fn compare(
    scope: &Value,
    q: &Check,
    now: u64,
    instances: &[Value],
    cursor: Option<bool>,
) -> Vec<Value> {
    let tool = &q.tool;
    let version = crate::tools::ALL
        .into_iter()
        .chain([crate::tools::Tool::Grok])
        .find(|t| t.name() == tool)
        .and_then(|t| {
            let v = t.profile()?.0;
            crate::tools::package::Package::verify(t).ok()?;
            Some(v)
        });
    let path = target(tool);
    let Ok(mut history) = HISTORY.lock() else {
        return vec![];
    };
    if history.len() > 4096 {
        history.clear()
    }
    let mut r = Report {
        history: &mut history,
        scope: json!([scope, q.operation]),
        now,
        items: vec![],
    };
    r.record("version", "", version, true);
    r.record("path", "", path.as_deref(), true);
    r.inventory(&q.inventory.clone().unwrap_or_default());
    if tool == "cursor" {
        r.record(
            "cursor",
            "",
            cursor.map(|legacy| if legacy { "旧脚本" } else { "已配置" }),
            cursor == Some(false),
        );
    }
    for i in instances {
        if let Some(id) = i["instance"].as_str() {
            r.record(
                "events",
                id,
                Some(match i["state"].as_str() {
                    Some("ready") => "已收到",
                    Some("attention") => "事件过期",
                    Some("not_applicable") => "禁用",
                    _ => "未验证",
                }),
                i["state"] == "ready",
            );
        }
    }
    r.items
}

#[test]
fn scoped_observations_do_not_infer_causality() {
    let mut db = History::new();
    let mut r = Report {
        history: &mut db,
        scope: json!(["device", "repo", "dsh"]),
        now: 1,
        items: vec![],
    };
    for k in [
        "version", "path", "skill", "mcp", "plugin", "hook", "cursor", "events",
    ] {
        r.record(k, "a", Some("before"), true);
        assert!(r.items.last().unwrap()["changed"].is_null());
        r.now += 1;
        r.record(k, "a", Some("after"), false);
        assert_eq!(r.items.last().unwrap()["changed"], true);
        r.record(k, "b", Some("after"), false);
        assert!(r.items.last().unwrap()["changed"].is_null());
    }
    r.scope = json!(["other", "repo", "dsh"]);
    r.record("path", "a", Some("private"), true);
    r.scope = json!(["device", "other", "dsh"]);
    r.record("path", "a", Some("private"), true);
    assert!(r.items.iter().rev().take(2).all(|x| x["changed"].is_null()));
    assert!(!json!(r.items).to_string().contains("private"));
}
#[test]
fn local_resolution_is_redacted() {
    let mut db = History::new();
    let mut r = Report {
        history: &mut db,
        scope: json!("isolated"),
        now: 1,
        items: vec![],
    };
    let mut seen = false;
    for t in ["dsh", "codex", "cargo"] {
        if let Some(a) = target(t) {
            r.record("path", t, Some(&a), true);
            r.record("path", t, target(t).as_deref(), true);
            assert_eq!(r.items.last().unwrap()["changed"], false);
            assert!(!json!(r.items).to_string().contains(&a));
            seen = true;
        }
    }
    println!("confirmed local resolution: {seen}");
}

#[test]
fn explicit_config_is_not_event_success() {
    let scope = json!({"project":"a","device":"b","tool":"cursor"});
    let mut check:Check=serde_json::from_value(json!({"operation":"hook","tool":"cursor","inventory":{"skill":true,"mcp":true,"hook":true}})).unwrap();
    let first = compare(
        &scope,
        &check,
        1,
        &[json!({"instance":"a","state":"ready"})],
        Some(false),
    );
    assert!(first.iter().all(|d| d["baseline"].is_null()));
    check.inventory = Some(Inventory {
        skill: Some(false),
        mcp: Some(false),
        hook: Some(true),
        ..Default::default()
    });
    let diff = compare(
        &scope,
        &check,
        2,
        &[json!({"instance":"a","state":"unknown"})],
        Some(true),
    );
    for kind in ["skill", "mcp", "cursor", "events"] {
        assert!(
            diff.iter()
                .any(|d| d["kind"] == kind && d["changed"] == true)
        );
    }
    assert!(
        diff.iter()
            .any(|d| d["kind"] == "hook" && d["changed"] == false)
    );
}
