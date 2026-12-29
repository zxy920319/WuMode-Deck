//! Project-specific opt-in. The older workspace recycle switch cannot
//! authorize these plans. Decisions always use a fresh local inventory.
use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
static REVISION: AtomicU64 = AtomicU64::new(0);

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub hours: u64,
    pub cap: u64,
    pub reserve: u64,
    pub automatic: bool,
}
fn id(row: &Value) -> String {
    hash(&json!([row["repo"], row["repoKey"]]))
}
fn valid(l: &Limits) -> bool {
    matches!(l.hours, 24 | 72 | 168)
        && (l.cap > 0 || l.reserve > 0)
        && l.cap <= 1 << 60
        && l.reserve <= 1 << 60
}
pub fn configure(
    state: &Path,
    project: &str,
    limits: Option<Limits>,
    confirm: impl FnOnce(&str) -> bool,
) -> crate::Result<()> {
    if project.len() != 64 || !project.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("请选择项目".into());
    }
    let k = format!("budget{project}");
    let c = db(state)?;
    if let Some(l) = limits {
        if !valid(&l) {
            return Err("请设置时间和至少一个空间阈值".into());
        }
        let data = panel(state)?;
        let item = data["items"]
            .as_array()
            .ok_or("请重新扫描")?
            .iter()
            .find(|r| r["cache"] == true && r["repoKey"].is_array() && id(r) == project)
            .ok_or("请重新扫描项目")?;
        let path = item["repo"].as_str().ok_or("项目失效")?;
        if json!(key(Path::new(path))?) != item["repoKey"] {
            return Err("项目已变化".into());
        }
        if l.automatic
            && !confirm(&format!(
                "每小时巡检 {path}\n缓存超过 {} GiB 或磁盘可用低于 {} GiB 时（0 表示关闭该条件），永久清理闲置满 {} 小时的 Rust、Go 缓存和 Python 字节码。npm 依赖和迁移目录仍需手动选择。",
                l.cap as f64 / 1073741824.,
                l.reserve as f64 / 1073741824.,
                l.hours
            ))
        {
            return Err("已取消".into());
        }
        REVISION.fetch_add(1, Ordering::SeqCst);
        save(&c, &k, &json!({"id":project,"repo":path,"limits":l}))?;
    } else {
        REVISION.fetch_add(1, Ordering::SeqCst);
        c.execute("DELETE FROM tree_review WHERE k=?", [k])?;
    }
    c.execute(
        "DELETE FROM tree_review WHERE k=?",
        [format!("notified:{project}")],
    )?;
    REVISION.fetch_add(1, Ordering::SeqCst);
    Ok(())
}
pub(super) fn pressure(l: &Limits, bytes: u64, repo: &Path) -> bool {
    (l.cap != 0 && bytes > l.cap)
        || (l.reserve != 0 && available(repo).is_some_and(|v| v >= 0 && (v as u64) < l.reserve))
}
fn eligible(row: &Value, hours: u64) -> bool {
    row["eligible"] == true
        && row["manualOnly"] != true
        && row["protected"] != true
        && row["held"] != true
        && row["active"] != true
        && row["pending"] != true
        && row["moved"] == false
        && row["cache"] == true
        && matches!(row["kind"].as_str(), Some(RUST | GO | PYTHON))
        && row["facts"]["ageHours"]
            .as_u64()
            .is_some_and(|n| n >= hours)
}
pub fn summary(state: &Path, panel: &Value) -> crate::Result<Vec<Value>> {
    let mut groups = BTreeMap::new();
    for policy in load(&db(state)?, "budget")? {
        let key = policy["id"].as_str().ok_or("预算失效")?.to_owned();
        groups.insert(key, policy);
    }
    let items = panel["items"].as_array().ok_or("扫描结果不可读")?;
    for row in items
        .iter()
        .filter(|v| v["cache"] == true && v["repoKey"].is_array())
    {
        let key = id(row);
        groups
            .entry(key.clone())
            .or_insert_with(|| json!({"id":key,"repo":row["repo"]}));
    }
    let mut totals = BTreeMap::<String, [u64; 4]>::new();
    for row in items.iter().filter(|v| v["cache"] == true) {
        let t = totals.entry(id(row)).or_default();
        t[0] += row["facts"]["singleBytes"].as_u64().unwrap_or_default();
        for (i, h) in [24, 72, 168].into_iter().enumerate() {
            if eligible(row, h) {
                t[i + 1] += row["facts"]["estimate"].as_u64().unwrap_or_default();
            }
        }
    }
    for (key, g) in &mut groups {
        let t = totals.get(key).copied().unwrap_or_default();
        g["bytes"] = json!(t[0]);
        g["trial"] = json!([t[1], t[2], t[3]]);
        g["present"] = json!(totals.contains_key(key));
        if totals.contains_key(key) {
            let repo = Path::new(g["repo"].as_str().ok_or("目录失效")?);
            let free = available(repo);
            let alert = serde_json::from_value::<Limits>(g["limits"].clone())
                .is_ok_and(|l| valid(&l) && pressure(&l, t[0], repo));
            g["alert"] = json!(alert);
            g["free"] = json!(free);
        }
    }
    Ok(groups.into_values().collect())
}

/// Same limits, pressure and eligibility checks used by hourly patrol.
/// No notices or markers are written while a user reviews the policy.
pub fn review_conditions(
    state: &Path,
    data: &Value,
    roots: &[PathBuf],
) -> crate::Result<Vec<Value>> {
    let rows = data["items"].as_array().ok_or("missing snapshot")?;
    summary(state, data)?
        .into_iter()
        .filter(|g| g.get("limits").is_some())
        .map(|g| {
            let l: Limits = serde_json::from_value(g["limits"].clone())?;
            if !valid(&l) {
                return Err("invalid budget".into());
            }
            let repo = Path::new(g["repo"].as_str().ok_or("missing repo")?);
            let status = if !l.automatic {
                "unapproved"
            } else if !roots.iter().any(|r| norm(repo).starts_with(norm(r))) {
                "outside"
            } else if g["present"] != true
                || (l.reserve != 0 && g["free"].as_i64().is_none_or(|v| v < 0))
            {
                "unknown"
            } else if g["alert"] != true {
                "under"
            } else if rows.iter().any(|v| {
                eligible(v, l.hours)
                    && g["id"] == id(v)
                    && v["path"].as_str().is_some_and(|s| {
                        let path = norm(Path::new(s));
                        path.starts_with(norm(repo))
                            && !roots.iter().any(|r| norm(r).starts_with(&path))
                    })
            }) {
                "ready"
            } else if rows
                .iter()
                .any(|v| g["id"] == id(v) && (v["protected"] == true || v["held"] == true))
            {
                "protected"
            } else {
                "waiting"
            };
            Ok(json!({"repo":g["repo"],"grant":l,"status":status}))
        })
        .collect()
}

pub fn patrol(
    state: &Path,
    roots: &[PathBuf],
    live: &impl Fn() -> bool,
) -> crate::Result<Vec<String>> {
    journal::batch(|| patrol_inner(state, roots, live))
}
fn patrol_inner(
    state: &Path,
    roots: &[PathBuf],
    live: &impl Fn() -> bool,
) -> crate::Result<Vec<String>> {
    let revision = REVISION.load(Ordering::SeqCst);
    let active = || revision == REVISION.load(Ordering::SeqCst) && live();
    let data = panel(state)?;
    let mut notes = appdata::tool_alerts(state, &active)
        .unwrap_or_else(|e| vec![format!("工具缓存预算检查失败 · {e}")]);
    let c = db(state)?;
    for g in summary(state, &data)? {
        if !active() {
            break;
        }
        let marker = format!("notified:{}", g["id"].as_str().ok_or("预算编号缺失")?);
        if g["alert"] != true {
            c.execute("DELETE FROM tree_review WHERE k=?", [marker])?;
            continue;
        }
        let l: Limits = serde_json::from_value(g["limits"].clone())?;
        let repo = Path::new(g["repo"].as_str().ok_or("目录失效")?);
        let Some(scope) = roots
            .iter()
            .filter(|r| norm(repo).starts_with(norm(r)))
            .min_by_key(|r| r.components().count())
        else {
            continue;
        };
        if load(&c, &marker)?.first() != Some(&g["limits"]) {
            notes.push(format!("缓存预算提醒 · {}", display(repo)));
            save(&c, &marker, &g["limits"])?;
        }
        if !l.automatic {
            continue;
        }
        let mut bytes = g["bytes"].as_u64().ok_or("统计未完成")?;
        let mut rows: Vec<_> = data["items"]
            .as_array()
            .ok_or("请重新扫描")?
            .iter()
            .filter(|v| eligible(v, l.hours) && g["id"] == id(v))
            .collect();
        rows.sort_by_key(|v| v["facts"]["written"].as_i64());
        for row in rows {
            if !active() || !pressure(&l, bytes, repo) {
                break;
            }
            let path = row["path"].as_str().ok_or("目录失效")?;
            if roots
                .iter()
                .any(|r| norm(r).starts_with(norm(Path::new(path))))
            {
                continue;
            }
            match selected_scoped(state, row, scope, &active) {
                Ok(()) => {
                    bytes =
                        bytes.saturating_sub(row["facts"]["estimate"].as_u64().unwrap_or_default());
                    notes.push(format!("{path} · 已移除，开发缓存"))
                }
                Err(e) => {
                    skipped(state, path, &e.to_string())?;
                    notes.push(format!("{path} · 已跳过 · {e}"));
                }
            }
        }
    }
    Ok(notes)
}

#[test]
fn budget_review_distinguishes_protected_manual_and_authorized_without_running_cleanup()
-> crate::Result<()> {
    let dir = tempfile::tempdir()?;
    let state = dir.path();
    let repo = state.join("fixture");
    std::fs::create_dir(&repo)?;
    let path = repo.join("cache");
    std::fs::create_dir(&path)?;
    let row = json!({"cache":true,"repo":repo,"repoKey":key(&repo)?,"path":path,
        "eligible":true,"kind":RUST,"moved":false,
        "facts":{"singleBytes":512,"ageHours":72,"estimate":400}});
    let project = id(&row);
    let c = db(state)?;
    let policy = json!({"id":project,"repo":repo,
        "limits":{"hours":24,"cap":100,"reserve":0,"automatic":true}});
    save(&c, &format!("budget{project}"), &policy)?;
    let roots = [repo.clone()];
    let review = |row: &Value| -> crate::Result<Value> {
        Ok(review_conditions(state, &json!({"items":[row]}), &roots)?[0]["status"].clone())
    };
    assert_eq!(review(&row)?, "ready");
    for flag in ["protected", "held", "manualOnly", "active", "pending"] {
        let mut guarded = row.clone();
        guarded[flag] = json!(true);
        assert!(!eligible(&guarded, 24));
        assert_eq!(
            review(&guarded)?,
            if matches!(flag, "protected" | "held") {
                "protected"
            } else {
                "waiting"
            }
        );
        let totals = summary(state, &json!({"items":[guarded]}))?;
        assert_eq!(totals[0]["bytes"], 512);
        assert_eq!(totals[0]["trial"], json!([0, 0, 0]));
    }
    let data = json!({"items":[row]});
    assert_eq!(
        review_conditions(state, &data, &[])?[0]["status"],
        "outside"
    );
    assert_eq!(load(&c, "budget")?, vec![policy]);
    assert!(load(&c, "notified:")?.is_empty());
    assert!(path.exists());
    Ok(())
}
