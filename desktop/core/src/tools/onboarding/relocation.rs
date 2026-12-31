//! Offline routing hints contain no credentials and never authorize a move.
//! The pinned CLI must re-read its own slot and verify the Hub on every try.
use super::*;
use crate::coordinator::local_data;
use crate::model_settings::assistant::projects;
use crate::{model_settings::assistant::relocation as assistant, store};
use rusqlite::{Connection, params};
use serde_json::json;
use sha2::{Digest, Sha256};

fn entropy() -> [u8; 32] {
    Sha256::digest("wumode-deck-route-v1").into()
}

#[derive(Serialize, Deserialize)]
pub struct Route {
    key: String,
    pub project: Project,
    label: String,
    checked: i64,
    previous: Option<String>,
    pending: Option<String>,
    #[serde(default)]
    selected_at: Option<i64>,
}

fn db(dir: &Path) -> Result<Connection> {
    let c = store::control(dir).map_err(|_| "storage")?;
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS hub_routes(slot BLOB PRIMARY KEY, route BLOB NOT NULL)",
    )
    .map_err(|_| "storage")?;
    Ok(c)
}
fn slot(p: &Project) -> Vec<u8> {
    Sha256::digest(format!(
        "{}:{}:{}:{}",
        p.workspace_id, p.project_id, p.device_id, p.use_device_flag
    ))
    .to_vec()
}
fn save(dir: &Path, r: &Route) -> Result<()> {
    save_in(&db(dir)?, r)
}
fn save_in(c: &Connection, r: &Route) -> Result<()> {
    let data = serde_json::to_vec(r).map_err(|_| "storage")?;
    let sealed = local_data(entropy(), &data, true).map_err(|_| "storage")?;
    c.execute(
        "INSERT OR REPLACE INTO hub_routes VALUES(?,?)",
        params![slot(&r.project), sealed],
    )
    .map_err(|_| "storage")?;
    Ok(())
}
pub fn routes(dir: &Path) -> Result<Vec<Route>> {
    read(dir, None)
}
fn read(dir: &Path, key: Option<Vec<u8>>) -> Result<Vec<Route>> {
    let c = db(dir)?;
    let sql = if key.is_some() {
        "SELECT slot,route FROM hub_routes WHERE slot=?"
    } else {
        "SELECT slot,route FROM hub_routes ORDER BY rowid DESC"
    };
    let mut stmt = c.prepare(sql).map_err(|_| "storage")?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(key), |row| {
            Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, Vec<u8>>(1)?))
        })
        .map_err(|_| "storage")?;
    rows.map(|s| {
        let (key, sealed) = s.map_err(|_| "storage")?;
        let data = local_data(entropy(), &sealed, false).map_err(|_| "storage")?;
        let r: Route = serde_json::from_slice(&data).map_err(|_| "storage")?;
        let p = &r.project;
        if key != slot(p)
            || !valid(&p.device_id)
            || !valid(&p.workspace_id)
            || !valid(&p.project_id)
            || !trusted_origin(&p.origin)
            || !valid(&r.key)
        {
            return Err("invalid");
        }
        Ok(r)
    })
    .collect()
}

// A hint can nominate one live candidate, never authorize it or fall back to another.
pub fn preferred(dir: &Path, projects: &[Project]) -> Option<usize> {
    let entries = routes(dir).ok()?;
    let last = entries.iter().filter_map(|r| r.selected_at).max()?;
    let mut matches = entries.iter().filter(|r| r.selected_at == Some(last));
    let route = matches.next()?;
    if matches.next().is_some() || route.pending.is_some() {
        return None;
    }
    projects
        .iter()
        .position(|p| p.business_access && !p.access_pending && p.same(&route.project))
}

// Only an explicit choice changes the preference. Checks and reconnects keep it.
pub fn observed(dir: &Path, p: &Project, selected: bool) -> Result<()> {
    let now = time::OffsetDateTime::now_utc();
    let mut r = match read(dir, Some(slot(p)))?.pop() {
        Some(old) if old.pending.is_some() => return Ok(()),
        Some(mut old) if old.project.same(p) => {
            old.project = p.clone();
            old
        }
        _ => Route {
            key: thread()?,
            project: p.clone(),
            label: String::new(),
            checked: 0,
            previous: None,
            pending: None,
            selected_at: None,
        },
    };
    r.label = p.name.clone().ok_or("invalid")?;
    r.checked = now.unix_timestamp();
    if selected {
        r.selected_at = Some((now.unix_timestamp_nanos() / 1000) as i64);
    }
    save(dir, &r)
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Check,
    Remember,
    Preview { target: String },
    Apply { target: String },
    Memory,
    Deck,
    VaultCheck,
    Vault,
}

fn diagnose(origin: &str) -> &'static str {
    let Ok(url) = url::Url::parse(origin) else {
        return "origin";
    };
    match crate::model_http::request(&url, Duration::from_secs(4), || true)
        .err()
        .and_then(|e| e.raw_os_error())
    {
        Some(12175 | 12037 | 12038 | 12045 | 12057 | 12170 | 12179) => "certificate",
        Some(12002 | 12007 | 12029 | 12030 | 12031) => "offline",
        _ => "probe",
    }
}

fn location(p: &Project, v: &Value) -> Result<bool> {
    let remembered = v["remembered"].as_bool().ok_or("unsupported")?;
    if v["project_id"] != p.project_id
        || v["scope"] != "selected_cli_profile"
        || v["state"] != "local"
        || (remembered && (v["device_id"] != p.device_id || v["workspace_id"] != p.workspace_id))
    {
        return Err("changed");
    }
    Ok(remembered)
}

fn products(p: &Project, source: &str, target: &str, apply: bool, v: &Value) -> Result<Value> {
    let products = &v["products"];
    let cli = products["cli"].as_str().ok_or("invalid")?;
    if v["project_id"] != p.project_id
        || v["device_id"] != p.device_id
        || v["workspace_id"] != p.workspace_id
        || v["source"] != source
        || v["target"] != target
        || v["confirmed"] != apply
        || products["deck"] != "refresh_required"
        || !(cli == "unchanged" || cli == if apply { "applied" } else { "verified_preview" })
    {
        return Err("identity");
    }
    let product = |name: &str| {
        products[name]
            .as_str()
            .filter(|s| {
                matches!(
                    *s,
                    "not_selected"
                        | "not_configured"
                        | "verified_preview"
                        | "applied"
                        | "unchanged"
                        | "unauthorized"
                        | "different_binding"
                        | "verification_unavailable"
                        | "unsafe_path"
                        | "incompatible_profile"
                        | "busy"
                        | "concurrent_change"
                        | "write_failed"
                        | "verify_disk"
                )
            })
            .unwrap_or("unavailable")
    };
    Ok(json!({"cli":cli,"memory":product("memory"),"vault":product("vault")}))
}

fn verified(thread: &str, p: &Project) -> Result<Project> {
    let mut row = list(thread)?
        .into_iter()
        .find(|r| p.same(r))
        .ok_or("changed")?;
    row.name = Some(row.verify(thread, false)?);
    Ok(row)
}

fn route(dir: &Path, key: &str) -> Result<Route> {
    routes(dir)?
        .into_iter()
        .find(|r| r.key == key)
        .ok_or("changed")
}

pub fn health(dir: &Path, key: &str) -> Result<Value> {
    let r = route(dir, key)?;
    assistant::health(dir, &r.project.project_id, &r.project.origin).map_err(|_| "unavailable")
}

pub struct Outcome {
    pub view: Value,
    pub refreshed: Option<Project>,
    pub moved: Option<Project>,
}

pub fn run(
    dir: &Path,
    key: &str,
    action: Action,
    confirm: impl FnOnce(&str) -> bool,
) -> Result<Outcome> {
    let mut r = route(dir, key)?;
    let source = r.project.clone();
    if matches!(action, Action::Remember) && source.business_access {
        let thread = thread()?;
        let rows = list(&thread)?;
        if !rows
            .iter()
            .any(|row| row.same(&source) && row.business_access && !row.access_pending)
        {
            return Err("changed");
        }
        let group: Vec<_> = rows
            .into_iter()
            .filter(|row| sibling(&source, row))
            .collect();
        if !confirm(&format!(
            "保存此设备在当前工作区的 Hub 身份？共 {} 个已授权项目。\\n{}\\n{}\\n{}",
            1 + group.len(),
            source.origin,
            source.workspace_id,
            source.device_id
        )) {
            return Err("cancelled");
        }
        let mut out = single(dir, &mut r, Action::Remember, |_| true)?;
        let mut remaining = 0;
        for mut row in group {
            let result = (|| -> Result<()> {
                row.name = Some(row.verify(&thread, false)?);
                observed(dir, &row, false)?;
                let mut other = read(dir, Some(slot(&row)))?.pop().ok_or("changed")?;
                single(dir, &mut other, Action::Remember, |_| true)?;
                Ok(())
            })();
            if result.is_err() {
                remaining += 1;
            }
        }
        out.view["remaining"] = json!(remaining);
        return Ok(out);
    }
    let apply = matches!(action, Action::Apply { .. });
    let mut out = single(dir, &mut r, action, confirm)?;
    if apply && let Some(target) = out.view["target"].as_str() {
        let mut remaining = usize::from(r.pending.is_some());
        for mut other in routes(dir)?
            .into_iter()
            .filter(|x| sibling(&source, &x.project) && x.pending.as_deref() == Some(target))
        {
            if retry(dir, &mut other).is_err() {
                remaining += 1
            }
        }
        out.view["remaining"] = json!(remaining);
        if remaining > 0 {
            out.view["partial"] = json!(true);
        }
    }
    Ok(out)
}

fn sibling(source: &Project, row: &Project) -> bool {
    source.business_access
        && row.business_access
        && !row.access_pending
        && row.project_id != source.project_id
        && source.workspace_id == row.workspace_id
        && source.device_id == row.device_id
        && source.origin == row.origin
}
fn single(
    dir: &Path,
    r: &mut Route,
    action: Action,
    confirm: impl FnOnce(&str) -> bool,
) -> Result<Outcome> {
    let thread = thread()?;
    let tmp = tempfile::tempdir().map_err(|_| "directory")?;
    let client = Client::local(&thread, tmp.path())?;
    let p = r.project.clone();
    execute(
        dir,
        r,
        action,
        confirm,
        |args| {
            let mut cmd = p.args("hub");
            cmd.extend_from_slice(args);
            client.invoke(&cmd)
        },
        |project| verified(&thread, project),
    )
}

fn finish_move(
    dir: &Path,
    r: &mut Route,
    source: &str,
    row: Project,
    change: Option<assistant::Change>,
) -> Result<()> {
    let mut c = db(dir)?;
    let tx = c
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| "storage")?;
    assistant::commit(&tx, &row, source, change).map_err(|_| "changed")?;
    r.previous = Some(source.into());
    r.project = row;
    r.pending = None;
    r.key = thread()?;
    r.checked = time::OffsetDateTime::now_utc().unix_timestamp();
    save_in(&tx, r)?;
    tx.commit().map_err(|_| "storage")?;
    assistant::reset_status();
    Ok(())
}

// A pending destination records the exact accepted move. Recheck the
// registration and require fresh CLI proof before touching each slot.
fn retry(dir: &Path, r: &mut Route) -> Result<()> {
    let target = r.pending.clone().ok_or("changed")?;
    let mut next = r.project.clone();
    next.origin = target.clone();
    if !projects::still_current(dir, &r.project) && !projects::still_current(dir, &next) {
        return Err("changed");
    }
    let current = route(dir, &r.key)?;
    if !current.project.same(&r.project) || current.pending != r.pending {
        return Err("changed");
    }
    let result = single(dir, r, Action::Apply { target }, |_| true)?;
    if result.refreshed.is_none() || r.pending.is_some() {
        return Err("pending");
    }
    Ok(())
}
pub(crate) fn resume_pending(dir: &Path) -> Result<bool> {
    let mut changed = false;
    for mut r in routes(dir)?.into_iter().filter(|r| r.pending.is_some()) {
        if retry(dir, &mut r).is_ok() {
            changed = true;
        }
    }
    Ok(changed)
}
fn stage(dir: &Path, r: &mut Route, group: &mut [Route], target: &str) -> Result<()> {
    let mut c = db(dir)?;
    let tx = c
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| "storage")?;
    assistant::check_scope(&tx, &r.project, &r.project.origin, target).map_err(|_| "changed")?;
    for entry in std::iter::once(r).chain(group.iter_mut()) {
        if entry.pending.as_deref().is_some_and(|p| p != target) {
            return Err("changed");
        }
        entry.pending = Some(target.into());
        save_in(&tx, entry)?;
    }
    tx.commit().map_err(|_| "storage")
}

fn execute(
    dir: &Path,
    r: &mut Route,
    action: Action,
    confirm: impl FnOnce(&str) -> bool,
    mut cli: impl FnMut(&[&str]) -> Result<Value>,
    verify: impl Fn(&Project) -> Result<Project>,
) -> Result<Outcome> {
    let p = r.project.clone();
    let local = cli(&["location"])?;
    let remembered = location(&p, &local)?;
    let origin = local["origin"]
        .as_str()
        .filter(|s| trusted_origin(s))
        .ok_or("invalid")?;
    let mut out = Outcome {
        view: json!({"origin":origin,"remembered":remembered,"pending":local["pending_writes"].as_u64()}),
        refreshed: None,
        moved: None,
    };
    if origin != p.origin {
        if matches!(action, Action::Vault | Action::VaultCheck) {
            return Err("changed");
        }
        if !remembered
            || (r.pending.as_deref() != Some(origin)
                && !(matches!(action, Action::Check)
                    && r.pending.is_none()
                    && local["previous_origin"] == p.origin))
        {
            return Err("changed");
        }
        // The CLI committed first. Re-read the same grant before moving any Deck state.
        let _guard = assistant::ROUTE.try_lock().map_err(|_| "busy")?;
        let mut target = p.clone();
        target.origin = origin.into();
        let row = verify(&target)?;
        if !row.same(&target) || (p.business_access && !row.business_access) {
            return Err("changed");
        }
        let (change, _) =
            assistant::prepare(dir, &p.project_id, &p.origin, origin).map_err(|_| "assistant")?;
        finish_move(dir, r, &p.origin, row.clone(), change)?;
        out.view["project"] = json!("verified");
        out.refreshed = Some(row);
        out.moved = Some(p);
        out.view["partial"] = json!(true);
        return Ok(out);
    }
    let identity = format!("{}\n{}\n{}", p.workspace_id, p.project_id, p.device_id);
    if matches!(action, Action::Check | Action::Remember) {
        let row = verify(&p).map_err(|e| if e == "offline" { diagnose(origin) } else { e })?;
        if matches!(action, Action::Remember) && !remembered {
            if !confirm(&format!(
                "保存当前 Hub 身份以备离线换址？\n{origin}\n{identity}"
            )) {
                return Err("cancelled");
            }
            let v = cli(&["remember", origin])?;
            if v["state"] != "remembered"
                || v["project_id"] != p.project_id
                || v["device_id"] != p.device_id
                || v["workspace_id"] != p.workspace_id
                || v["origin"] != origin
            {
                return Err("identity");
            }
            out.view["remembered"] = json!(true);
        }
        observed(dir, &row, false)?;
        out.view["hub"] = json!("verified");
        out.view["project"] = json!("verified");
        out.refreshed = Some(row);
        return Ok(out);
    }
    if !remembered {
        return Err("anchor");
    }
    if local["pending_writes"].as_u64() != Some(0) {
        return Err("pending");
    }
    let previous = r.previous.clone();
    let (source, target, only, apply) = match &action {
        Action::Preview { target } | Action::Apply { target } => (
            origin,
            target.as_str(),
            None,
            matches!(action, Action::Apply { .. }),
        ),
        Action::VaultCheck | Action::Vault => (
            previous.as_deref().ok_or("changed")?,
            origin,
            Some("vault"),
            matches!(action, Action::Vault),
        ),
        Action::Memory | Action::Deck => (
            previous.as_deref().ok_or("changed")?,
            origin,
            Some(if matches!(action, Action::Deck) {
                "cli"
            } else {
                "memory"
            }),
            true,
        ),
        _ => return Err("invalid"),
    };
    if source == target || target.len() > 512 || !trusted_origin(target) || !trusted_origin(source)
    {
        return Err("origin");
    }
    if only.is_none() || only == Some("cli") {
        assistant::check_scope(&db(dir)?, &p, source, target).map_err(|_| "changed")?;
    }
    let mut args = vec!["products", source, target];
    if let Some(name) = only {
        args.push(name)
    }
    let probe = cli(&args).map_err(|e| if e == "probe" { diagnose(target) } else { e })?;
    let preview = products(&p, source, target, false, &probe)?;
    out.view["hub"] = json!("verified");
    // Product checks use the Vault slot's own grant. Neither vault prepare
    // nor the project-level management command is a substitute for it.
    if only == Some("vault") {
        let check = |v: &Value| -> Result<Value> {
            if v["cli"] != "unchanged" || v["memory"] != "not_selected" {
                return Err("changed");
            }
            Ok(json!({"vault":v["vault"]}))
        };
        out.view["products"] = check(&preview)?;
        if apply && preview["vault"] == "verified_preview" {
            if !confirm(&format!(
                "仅重试保险库同步？\n{source} → {target}\n{identity}"
            )) {
                return Err("cancelled");
            }
            args.push("--confirm");
            out.view["products"] = check(&products(&p, source, target, true, &cli(&args)?)?)?;
        }
        return Ok(out);
    }
    out.view["products"] = preview;
    out.view["target"] = json!(target);
    if !apply {
        return Ok(out);
    }
    let mut group = if only.is_none() && r.pending.is_none() {
        routes(dir)?
            .into_iter()
            .filter(|x| sibling(&p, &x.project))
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let title = match only {
        Some("memory") => "仅重试 Memory 同步？",
        Some("cli") => "仅重试 Deck 接单连接？",
        _ => "同步当前设备在同一工作区内已核验项目的 Hub 地址？",
    };
    let mut prompt = format!("{title}\n{source} → {target}\n{identity}");
    if only.is_none() {
        prompt.push_str(&format!(
            "\\n共 {} 个项目，逐项核对已有连接。",
            1 + group.len()
        ));
        for name in ["cli", "memory", "vault"] {
            let state = match out.view["products"][name].as_str() {
                Some("verified_preview") => "预览通过",
                Some("unchanged" | "not_selected") => "无需更改",
                Some("not_configured") => "未配置",
                Some("unauthorized") => "目标服务拒绝访问",
                Some("different_binding") => "属于其他连接",
                _ => "未通过核对",
            };
            prompt.push_str(&format!("\n{state} · {name}"));
        }
    }
    if !confirm(&prompt) {
        return Err("cancelled");
    }
    let deck = only.is_none() || only == Some("cli");
    let _guard = if deck {
        Some(assistant::ROUTE.try_lock().map_err(|_| "busy")?)
    } else {
        None
    };
    // Repeat the proof after native consent, before any use of the assistant grant.
    let proof = cli(&args)?;
    if products(&p, source, target, false, &proof)? != out.view["products"] {
        return Err("changed");
    }
    let (change, deck_state) = if deck {
        assistant::prepare(dir, &p.project_id, source, target).map_err(|e| {
            if crate::model_settings::assistant::connection_failure(e.as_ref()) == "unconfirmed" {
                "restricted"
            } else {
                "assistant"
            }
        })?
    } else {
        (None, "not_selected")
    };
    if only.is_none() {
        stage(dir, r, &mut group, target)?;
    }
    args.push("--confirm");
    out.view["products"] = products(&p, source, target, true, &cli(&args)?)?;
    out.view["origin"] = json!(target);
    if !deck {
        out.view["products"]["deck"] = json!("not_selected");
        return Ok(out);
    }
    let mut destination = p.clone();
    destination.origin = target.to_owned();
    let result = verify(&destination).and_then(|row| {
        if !row.same(&destination) || (p.business_access && !row.business_access) {
            return Err("changed");
        }
        let status = if change.is_some() {
            "applied"
        } else {
            deck_state
        };
        finish_move(dir, r, source, row.clone(), change)?;
        out.view["products"]["deck"] = json!(status);
        out.view["project"] = json!("verified");
        out.refreshed = Some(row);
        Ok(())
    });
    if let Err(e) = result {
        out.view["partial"] = json!(true);
        out.view["project"] = json!(e);
        out.view["products"]["deck"] = json!(e);
    }
    out.moved = Some(p);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    // These scenarios deliberately exercise the process-wide route lock.
    static MOVE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn project() -> Project {
        Project {
            project_id: thread().unwrap(),
            device_id: thread().unwrap(),
            workspace_id: thread().unwrap(),
            origin: "https://old.invalid".into(),
            use_device_flag: true,
            business_access: true,
            access_pending: false,
            name: Some("demo".into()),
        }
    }
    #[test]
    fn only_a_chosen_live_exact_route_can_resume() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let a = project();
        let b = project();
        let live = [a.clone(), b.clone()];
        observed(dir, &a, false).unwrap();
        assert_eq!(preferred(dir, &live), None);
        observed(dir, &b, true).unwrap();
        observed(dir, &a, false).unwrap();
        assert_eq!(preferred(dir, &live), Some(1));
        for other in [
            Project {
                origin: a.origin.replace("old", "new"),
                ..b.clone()
            },
            Project {
                device_id: a.device_id.clone(),
                ..b.clone()
            },
            Project {
                workspace_id: a.workspace_id.clone(),
                ..b.clone()
            },
            Project {
                use_device_flag: false,
                ..b.clone()
            },
            Project {
                business_access: false,
                ..b.clone()
            },
            Project {
                access_pending: true,
                ..b.clone()
            },
        ] {
            assert_eq!(preferred(dir, &[a.clone(), other]), None);
        }
        let mut saved = read(dir, Some(slot(&b))).unwrap().pop().unwrap();
        saved.pending = Some("https://new.invalid".into());
        save(dir, &saved).unwrap();
        assert_eq!(preferred(dir, &live), None);
        assert_eq!(preferred(dir, std::slice::from_ref(&a)), None);
    }
    fn local(p: &Project) -> Value {
        json!({"state":"local","scope":"selected_cli_profile","origin":p.origin,"project_id":p.project_id,"device_id":p.device_id,"workspace_id":p.workspace_id,"remembered":true,"pending_writes":0})
    }
    fn preview(p: &Project, target: &str) -> Value {
        json!({"source":p.origin,"target":target,"project_id":p.project_id,"device_id":p.device_id,"workspace_id":p.workspace_id,"confirmed":false,"products":{"cli":"verified_preview","deck":"refresh_required","memory":"unauthorized","vault":"not_configured","secret":"never"}})
    }
    #[test]
    fn offline_preview_is_read_only_and_refuses_stale_or_unsafe_routes() {
        let _scenario = MOVE_TEST.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let p = project();
        observed(dir.path(), &p, false).unwrap();
        let mut r = routes(dir.path()).unwrap().remove(0);
        let target = "https://new.invalid";
        let mut probe = preview(&p, target);
        assert!(
            products(&p, &p.origin, target, false, &probe)
                .unwrap()
                .get("secret")
                .is_none()
        );
        for field in [
            "device_id",
            "workspace_id",
            "project_id",
            "source",
            "target",
            "confirmed",
        ] {
            let mut changed = probe.clone();
            changed[field] = json!("changed");
            assert!(products(&p, &p.origin, target, false, &changed).is_err());
        }
        let mut run = |action, answer: Value| {
            execute(
                dir.path(),
                &mut r,
                action,
                |prompt| {
                    for identity in [&p.origin, &p.project_id, &p.device_id, &p.workspace_id] {
                        assert!(prompt.contains(identity));
                    }
                    assert!(
                        prompt.contains(target) && prompt.contains("目标服务拒绝访问 · memory")
                    );
                    assert!(prompt.contains("预览通过 · cli") && prompt.contains("未配置 · vault"));
                    false
                },
                |args| {
                    assert!(!args.contains(&"--confirm"));
                    if args == ["location"] {
                        Ok(local(&p))
                    } else {
                        assert_eq!(args, ["products", &p.origin, target]);
                        Ok(answer.clone())
                    }
                },
                |_| panic!("old host must not be contacted"),
            )
        };
        for bad in [
            "http://new.invalid",
            "https://u@new.invalid",
            "https://new.invalid/path",
            "https://old.invalid",
        ] {
            assert!(matches!(
                run(Action::Preview { target: bad.into() }, probe.clone()),
                Err("origin")
            ));
        }
        assert!(
            run(
                Action::Preview {
                    target: target.into()
                },
                probe.clone()
            )
            .is_ok()
        );
        assert!(matches!(
            run(
                Action::Apply {
                    target: target.into()
                },
                probe.clone()
            ),
            Err("cancelled")
        ));
        probe["device_id"] = json!(thread().unwrap());
        assert!(matches!(
            run(
                Action::Apply {
                    target: target.into()
                },
                probe
            ),
            Err("identity")
        ));
        assert!(routes(dir.path()).unwrap()[0].project.same(&p));
    }

    #[test]
    fn changed_product_after_preview_never_writes_or_retries() {
        let _scenario = MOVE_TEST.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let p = project();
        observed(dir.path(), &p, true).unwrap();
        let mut r = routes(dir.path()).unwrap().remove(0);
        let target = "https://new.invalid";
        let mut calls = Vec::new();
        let outcome = execute(
            dir.path(),
            &mut r,
            Action::Apply {
                target: target.into(),
            },
            |_| true,
            |args| {
                assert!(!args.contains(&"--confirm"));
                calls.push(args[0].to_owned());
                if args == ["location"] {
                    return Ok(local(&p));
                }
                let mut answer = preview(&p, target);
                if calls.len() == 3 {
                    answer["products"]["memory"] = json!("verified_preview");
                }
                Ok(answer)
            },
            |_| panic!("never contact the old host"),
        );
        assert!(matches!(outcome, Err("changed")));
        assert_eq!(calls, ["location", "products", "products"]);
        assert!(routes(dir.path()).unwrap()[0].pending.is_none());
    }
    #[test]
    fn workspace_move_stages_exact_siblings_before_first_write() {
        let _guard = MOVE_TEST.lock().unwrap();
        use crate::model_settings::assistant::{projects::workspace_rows, set_deck_hub};
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let first = project();
        let second = Project {
            project_id: thread().unwrap(),
            ..first.clone()
        };
        let target = "https://new.invalid";
        set_deck_hub(dir, &first.origin, Some(&first.device_id)).unwrap();
        workspace_rows(dir, vec![first.clone(), second.clone()]).unwrap();
        for row in [
            first.clone(),
            second.clone(),
            Project {
                device_id: thread().unwrap(),
                ..project()
            },
            Project {
                workspace_id: thread().unwrap(),
                ..second.clone()
            },
        ] {
            observed(dir, &row, false).unwrap();
        }
        let mut a = read(dir, Some(slot(&first))).unwrap().pop().unwrap();
        let apply = |r: &mut Route, interrupt: bool| {
            let p = r.project.clone();
            execute(
                dir,
                r,
                Action::Apply {
                    target: target.into(),
                },
                |_| true,
                |args| {
                    if args[0] == "location" {
                        return Ok(local(&p));
                    }
                    let mut proof = preview(&p, target);
                    if args.last() == Some(&"--confirm") {
                        if interrupt {
                            return Err("offline");
                        }
                        proof["confirmed"] = json!(true);
                        proof["products"]["cli"] = json!("applied");
                    }
                    Ok(proof)
                },
                |row| Ok(row.clone()),
            )
        };
        assert!(apply(&mut a, true).is_err());
        assert_eq!(
            routes(dir)
                .unwrap()
                .iter()
                .filter(|r| r.pending.is_some())
                .count(),
            2
        );
        let mut b = read(dir, Some(slot(&second))).unwrap().pop().unwrap();
        let moved_b = apply(&mut b, false).unwrap().refreshed.unwrap();
        assert_eq!(
            routes(dir)
                .unwrap()
                .iter()
                .filter(|r| r.pending.is_some())
                .count(),
            1
        );
        assert!(projects::still_current(dir, &moved_b));
        let mut resumed = read(dir, Some(slot(&first))).unwrap().pop().unwrap();
        let moved_a = apply(&mut resumed, false).unwrap().refreshed.unwrap();
        assert_eq!(
            workspace_rows(dir, vec![moved_a, moved_b]).unwrap().len(),
            2
        );
        assert!(routes(dir).unwrap().iter().all(|r| r.pending.is_none()));
    }
    #[test]
    fn registered_move_survives_reopen_and_never_switches_authority() {
        let _scenario = MOVE_TEST.lock().unwrap();
        use crate::model_settings::assistant::{deck_hub, projects::workspace_rows, set_deck_hub};
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let p = project();
        let target = "https://new.invalid";
        set_deck_hub(dir, &p.origin, Some(&p.device_id)).unwrap();
        workspace_rows(dir, vec![p.clone()]).unwrap();
        observed(dir, &p, true).unwrap();
        let mut r = routes(dir).unwrap().remove(0);
        let mut denied = p.clone();
        denied.workspace_id = thread().unwrap();
        assert!(assistant::check_scope(&db(dir).unwrap(), &denied, &p.origin, target).is_err());
        denied = p.clone();
        denied.device_id = thread().unwrap();
        assert!(assistant::check_scope(&db(dir).unwrap(), &denied, &p.origin, target).is_err());
        let result = execute(
            dir,
            &mut r,
            Action::Apply {
                target: target.into(),
            },
            |_| true,
            |args| {
                if args == ["location"] {
                    return Ok(local(&p));
                }
                let mut proof = preview(&p, target);
                if args.contains(&"--confirm") {
                    proof["confirmed"] = json!(true);
                    proof["products"]["cli"] = json!("applied");
                }
                Ok(proof)
            },
            |row| Ok(row.clone()),
        )
        .unwrap();
        let moved = result.refreshed.unwrap();
        assert_eq!(deck_hub(dir).unwrap().as_deref(), Some(target));
        assert_eq!(
            workspace_rows(dir, vec![p.clone(), moved.clone()]).unwrap(),
            vec![moved.clone()]
        );
        assert!(routes(dir).unwrap()[0].project.same(&moved));
        let mut revoked = moved.clone();
        revoked.business_access = false;
        assert_eq!(workspace_rows(dir, vec![revoked]), Err("restricted"));
        set_deck_hub(dir, "", None).unwrap();
        assert!(assistant::check_scope(&db(dir).unwrap(), &moved, &p.origin, target).is_err());
    }

    #[test]
    fn interrupted_move_recovers_the_exact_slot_only() {
        let _scenario = MOVE_TEST.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut p = project();
        observed(dir.path(), &p, false).unwrap();
        let mut r = routes(dir.path()).unwrap().remove(0);
        let key = r.key.clone();
        let before = p.origin.clone();
        p.origin = "https://new.invalid".into();
        let recover = |r: &mut Route| {
            execute(
                dir.path(),
                r,
                Action::Check,
                |_| panic!(),
                |args| {
                    assert_eq!(args, ["location"]);
                    Ok(local(&p))
                },
                |row| Ok(row.clone()),
            )
        };
        assert!(matches!(recover(&mut r), Err("changed")));
        use crate::model_settings::assistant::{deck_hub, projects::workspace_rows, set_deck_hub};
        set_deck_hub(dir.path(), &before, Some(&p.device_id)).unwrap();
        workspace_rows(dir.path(), vec![r.project.clone()]).unwrap();
        r.pending = Some(p.origin.clone());
        save(dir.path(), &r).unwrap();
        assert!(matches!(
            execute(
                dir.path(),
                &mut r,
                Action::Check,
                |_| panic!(),
                |_| Ok(local(&p)),
                |_| Err("offline")
            ),
            Err("offline")
        ));
        assert_eq!(
            deck_hub(dir.path()).unwrap().as_deref(),
            Some(before.as_str())
        );
        r = routes(dir.path()).unwrap().remove(0);
        assert!(recover(&mut r).unwrap().view["partial"] == true);
        let saved = routes(dir.path()).unwrap().remove(0);
        assert_eq!(
            deck_hub(dir.path()).unwrap().as_deref(),
            Some(p.origin.as_str())
        );
        assert!(workspace_rows(dir.path(), vec![p.clone()]).is_ok());
        assert_ne!(saved.key, key);
        assert_eq!(saved.previous, Some(before));
        assert!(saved.project.same(&p));
    }

    #[test]
    fn vault_retry_does_not_confirm_or_switch_profiles_when_access_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let p = project();
        observed(dir.path(), &p, false).unwrap();
        let mut r = routes(dir.path()).unwrap().remove(0);
        r.previous = Some("https://original.invalid".into());
        for state in [
            "not_configured",
            "unauthorized",
            "different_binding",
            "unsafe_path",
            "verification_unavailable",
        ] {
            let result = execute(
                dir.path(),
                &mut r,
                Action::Vault,
                |_| panic!("no new grant"),
                |args| {
                    if args == ["location"] {
                        return Ok(local(&p));
                    }
                    assert_eq!(
                        args,
                        ["products", "https://original.invalid", &p.origin, "vault"]
                    );
                    let mut reply = preview(&p, &p.origin);
                    reply["source"] = json!("https://original.invalid");
                    reply["products"] = json!({
                        "cli":"unchanged", "memory":"not_selected",
                        "vault":state, "deck":"refresh_required"
                    });
                    Ok(reply)
                },
                |_| panic!("unexpected project refresh"),
            )
            .unwrap();
            assert_eq!(result.view["products"], json!({"vault":state}));
            assert!(result.moved.is_none() && result.refreshed.is_none());
        }
    }

    fn check_roots(dir: &Path, id: [u8; 16], scope: &[u8]) -> crate::Result<()> {
        use crate::scan::saved;
        let root = dir.parent().unwrap().join("repo").canonicalize()?;
        assert_eq!(saved::list(dir)?.len(), 1);
        assert_eq!(saved::path(dir, id)?, root);
        let expected = dir.parent().unwrap().join("repo");
        let outside = dir.parent().unwrap().join("outside");
        let grant = saved::authorize(dir, id, false, |path| Path::new(path) == expected)?;
        assert_eq!(grant.scope()?, scope);
        assert_eq!(grant.ranges(), vec![expected.to_string_lossy()]);
        assert!(saved::authorize(dir, id, false, |path| Path::new(path) == outside).is_err());
        assert!(!grant.allows_hashing());
        assert!(grant.capacity()?.2 > 0);
        grant.revoke();
        assert!(grant.capacity().is_err());
        let mut unknown = id;
        unknown[0] ^= 1;
        assert!(saved::authorize(dir, unknown, false, |_| panic!("unknown root")).is_err());
        assert!(saved::authorize(dir, id, false, |_| false).is_err());
        assert_eq!(std::fs::read(root.join("tracked"))?, b"same");
        assert_eq!(
            std::fs::read(dir.parent().unwrap().join("outside/marker"))?,
            b"outside"
        );
        assert_eq!(
            db(dir)?.query_row("SELECT count(*) FROM scans", [], |row| row
                .get::<_, usize>(0))?,
            0
        );
        Ok(())
    }

    #[test]
    #[ignore = "requires isolated CLI build, synthetic DPAPI slot and loopback TLS Hub"]
    fn loopback_move() -> crate::Result<()> {
        use std::{
            fs,
            io::Write,
            process::{Command, Stdio},
        };
        let fixture: Value = serde_json::from_reader(std::io::stdin().lock())?;
        let temp = tempfile::tempdir()?;
        let home = temp.path();
        let target = fixture["target"].as_str().unwrap();
        let mut p: Project = serde_json::from_value(fixture["project"].clone())?;
        p.name = Some("demo".into());
        assert!(valid(&p.project_id) && p.origin.starts_with("https://127.0.0.1:"));
        let bin = home.join(".local/bin");
        fs::create_dir_all(&bin)?;
        fs::copy(std::env::var("WUMODE_FIXTURE_CLI")?, bin.join("wumode.exe"))?;
        let slot = home
            .join("AppData/Roaming/WuMode/projects")
            .join(&p.project_id)
            .join("WuMode");
        fs::create_dir_all(&slot)?;
        fs::create_dir_all(home.join("AppData/Local"))?;
        fs::write(
            slot.join("codex-device.dpapi"),
            serde_json::from_value::<Vec<u8>>(fixture["profile"].clone())?,
        )?;
        let dir = home.join("deck");
        fs::create_dir(&dir)?;
        assert!(valid(&p.device_id));
        let vault_dir = home.join("AppData/Roaming/WuMode/products/vault");
        fs::create_dir_all(&vault_dir)?;
        let vault = vault_dir.join(format!("{}.dpapi", p.device_id));
        let fixture_bytes =
            |name: &str| serde_json::from_value::<Vec<u8>>(fixture[name].clone()).unwrap();
        fs::write(&vault, fixture_bytes("existing"))?;
        let repo = home.join("repo");
        fs::create_dir_all(repo.join(".git"))?;
        fs::write(repo.join("tracked"), b"same")?;
        fs::create_dir(home.join("outside"))?;
        fs::write(home.join("outside/marker"), b"outside")?;
        let choice = crate::scan::saved::remember(&dir, &repo)?;
        let scope = crate::scan::saved::saved_scope(&dir, choice)?;
        check_roots(&dir, choice, &scope)?;
        assistant::setup(
            &dir,
            &p.project_id,
            &p.origin,
            target,
            fixture["model"].as_str().unwrap(),
        )?;
        observed(&dir, &p, false)?;
        let mut r = routes(&dir)?.remove(0);
        let tmp = tempfile::tempdir()?;
        let thread = thread()?;
        let run = |args: &[&str]| invoke_at(home, &thread, tmp.path(), args);
        let mut attempt = |action, consent| {
            execute(
                &dir,
                &mut r,
                action,
                |_| consent,
                |args| {
                    let mut cmd = p.args("hub");
                    cmd.extend_from_slice(args);
                    run(&cmd)
                },
                |expected| {
                    let mut row = parse_routes(run(&["projects", "--access-read-only"])?)?
                        .into_iter()
                        .find(|row| row.same(expected))
                        .ok_or("missing route")?;
                    row.name = Some(row.inspect(&thread, false, |op| run(&row.args(op)))?.0);
                    Ok(row)
                },
            )
        };
        let apply = || Action::Apply {
            target: target.into(),
        };
        assert!(matches!(attempt(apply(), false), Err("cancelled")));
        let out = attempt(apply(), true)?;
        assert_eq!(out.view["products"]["deck"], "applied");
        assert_eq!(out.view["project"], "verified");
        assert_eq!(out.view["products"]["vault"], "verification_unavailable");
        assert_eq!(fs::read(&vault)?, fixture_bytes("existing"));
        assistant::receive(&dir)?;
        let cli = fs::read(slot.join("codex-device.dpapi"))?;
        let link = || {
            db(&dir)
                .unwrap()
                .query_row("SELECT sealed FROM assistant_link WHERE id=1", [], |row| {
                    row.get::<_, Vec<u8>>(0)
                })
                .unwrap()
        };
        let before = link();
        assert_eq!(
            attempt(Action::VaultCheck, false)?.view["products"]["vault"],
            "verified_preview"
        );
        assert!(matches!(attempt(Action::Vault, false), Err("cancelled")));
        assert_eq!(fs::read(&vault)?, fixture_bytes("existing"));
        assert_eq!(
            attempt(Action::Vault, true)?.view["products"],
            json!({"vault":"applied"})
        );
        assert_eq!(
            attempt(Action::Vault, true)?.view["products"],
            json!({"vault":"unchanged"})
        );
        let moved = fs::read(&vault)?;
        assert_ne!(moved, fixture_bytes("existing"));
        assert_eq!(link(), before);
        assert_eq!(fs::read(slot.join("codex-device.dpapi"))?, cli);
        check_roots(&dir, choice, &scope)?;
        assert_eq!(
            health(&dir, &routes(&dir)?[0].key)?["receiver"],
            "registered"
        );
        let mut child = Command::new(std::env::current_exe()?)
            .args(["--ignored", "loopback_restart", "--nocapture"])
            .stdin(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(&serde_json::to_vec(&(&dir, target, choice, &scope))?)?;
        assert!(child.wait()?.success());
        assert_eq!(fs::read(&vault)?, moved);
        for state in ["expired", "revoked"] {
            fs::write(&vault, fixture_bytes(state))?;
            assert_eq!(
                attempt(Action::Vault, true)?.view["products"]["vault"],
                "unauthorized"
            );
            assert_eq!(fs::read(&vault)?, fixture_bytes(state));
        }
        fs::remove_file(&vault)?;
        assert_eq!(
            attempt(Action::Vault, true)?.view["products"]["vault"],
            "not_configured"
        );
        assert!(!vault.exists());
        assert_eq!(link(), before);
        assert_eq!(fs::read(slot.join("codex-device.dpapi"))?, cli);
        check_roots(&dir, choice, &scope)?;
        crate::scan::saved::forget(&dir, choice)?;
        assert_eq!(
            attempt(Action::Vault, true)?.view["products"]["vault"],
            "not_configured"
        );
        assert!(crate::scan::saved::list(&dir)?.is_empty());
        assert!(
            crate::scan::saved::authorize(&dir, choice, false, |_| panic!("forgotten root"))
                .is_err()
        );
        Ok(())
    }

    #[test]
    #[ignore = "child of loopback_move, isolated profile only"]
    fn loopback_restart() -> crate::Result<()> {
        let (dir, target, choice, scope): (std::path::PathBuf, String, [u8; 16], Vec<u8>) =
            serde_json::from_reader(std::io::stdin().lock())?;
        assert!(dir.starts_with(std::env::temp_dir()) && dir.ends_with("deck"));
        let mut r = routes(&dir)?.remove(0);
        assert_eq!(r.project.origin, target);
        let tmp = tempfile::tempdir()?;
        let p = r.project.clone();
        let thread = thread()?;
        let checked = execute(
            &dir,
            &mut r,
            Action::VaultCheck,
            |_| panic!(),
            |args| {
                let mut cmd = p.args("hub");
                cmd.extend_from_slice(args);
                invoke_at(dir.parent().unwrap(), &thread, tmp.path(), &cmd)
            },
            |_| panic!(),
        )?;
        assert_eq!(
            checked.view["products"],
            json!({"vault":"verified_preview"})
        );
        check_roots(&dir, choice, &scope)?;
        assistant::restart(&dir, &target)?;
        assert_eq!(health(&dir, &r.key)?["receiver"], "registered");
        Ok(())
    }
}
