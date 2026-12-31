//! Browser access is independent of the development binding and the agent client.
use super::*;
use crate::overview::{pulls, trees};
use rusqlite::OptionalExtension;
use std::path::PathBuf;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Query {
    pub project: Option<String>,
    pub device: Option<String>,
    pub locate: bool,
    pub choice: Option<String>,
    pub task: Option<String>,
    pub check: Option<super::readiness::Check>,
}

#[derive(Deserialize, Serialize)]
struct Summary {
    schema_version: u8,
    project_id: String,
    name: String,
    repository: Option<Repository>,
    instruction_revision: u64,
    policy: Option<Policy>,
}
#[derive(Deserialize, Serialize)]
struct Policy {
    revision: u64,
    ticket: String,
    delivery: String,
}
#[derive(Deserialize, Serialize)]
struct Repository {
    provider: String,
    id: u64,
    full_name: String,
    target: String,
    binding_revision: u64,
}

fn safe_summary(v: Value, p: &str) -> Result<Summary> {
    let s: Summary = serde_json::from_value(v)?;
    if s.schema_version != 1 || s.project_id != p || s.name.trim().is_empty() || s.name.len() > 512
    {
        return Err("unsupported".into());
    }
    if let Some(r) = &s.repository
        && (r.provider != "github"
            || r.id == 0
            || r.binding_revision == 0
            || crate::review::PullRequest::parse(&format!(
                "https://github.com/{}/pull/1",
                r.full_name
            ))
            .is_err())
    {
        return Err("unsupported".into());
    }
    Ok(s)
}
fn error(e: Box<dyn std::error::Error + Send + Sync>) -> Value {
    let code = if connection_failure(e.as_ref()) == "unconfirmed" {
        "denied"
    } else if e
        .downcast_ref::<std::io::Error>()
        .is_some_and(|v| v.kind() == std::io::ErrorKind::Unsupported)
    {
        "unsupported"
    } else {
        "offline"
    };
    json!({"state":code})
}
fn key(origin: &str, device: &str, p: &str, r: &Repository) -> String {
    format!(
        "{:x}",
        Sha256::digest(format!(
            "{}|{}|{}|{}|{}",
            origin, device, p, r.id, r.binding_revision
        ))
    )
}
fn remembered(dir: &Path, k: &str) -> Result<Option<PathBuf>> {
    let c = db(dir)?;
    if !c.table_exists(None, "project_folders")? {
        return Ok(None);
    }
    let raw: Option<Vec<u8>> = c
        .query_row("SELECT body FROM project_folders WHERE k=?", [k], |r| {
            r.get(0)
        })
        .optional()?;
    raw.map(|b| {
        Ok(serde_json::from_slice(&local_data(
            Sha256::digest(k).into(),
            &b,
            false,
        )?)?)
    })
    .transpose()
}
fn remember(dir: &Path, k: &str, path: &Path) -> Result<()> {
    let c = db(dir)?;
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS project_folders(k TEXT PRIMARY KEY,body BLOB NOT NULL)",
    )?;
    let body = local_data(Sha256::digest(k).into(), &serde_json::to_vec(path)?, true)?;
    c.execute(
        "INSERT OR REPLACE INTO project_folders VALUES(?,?)",
        rusqlite::params![k, body],
    )?;
    Ok(())
}
fn same_link(dir: &Path, l: &Link) -> bool {
    load(dir)
        .ok()
        .flatten()
        .is_some_and(|v| v.device == l.device && v.origin == l.origin && v.token == l.token)
}
fn list(v: &Value, name: &str) -> Vec<Value> {
    v["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| {
            row["github"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(name))
                && row["path"].is_string()
                && row["id"].is_string()
        })
        .map(|r| json!({"path":r["path"],"id":r["id"],"branch":r["branch"]}))
        .collect()
}

fn valid_key(key: &str) -> bool {
    key.len() <= 64
        && key.split_once('-').is_some_and(|(prefix, n)| {
            !prefix.is_empty()
                && prefix
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
                && !n.is_empty()
                && n.bytes().all(|b| b.is_ascii_digit())
        })
}

fn inspect(
    dir: &Path,
    l: &Link,
    p: &str,
    out: &mut Value,
    check: &super::readiness::Check,
    task: Option<&str>,
) -> Result<()> {
    out["readiness"] = super::readiness::inspect(dir, l, p, out, check)?;
    let Some(key) = task else { return Ok(()) };
    let url = format!("{}/app/#board?project={p}&ticket={key}", l.origin);
    if !valid_key(key) || target(&url)? != (l.origin.clone(), p.to_owned()) {
        return Err("target".into());
    }
    let mut result = match check.operation.as_str() {
        "manual" if out["state"] == "ready" => json!({"state":"checked"}),
        "manual" => json!({"state":"copy"}),
        "development" if out["state"] == "ready" && out["readiness"]["state"] == "ready" => {
            let Some(b) = l.for_project(p) else {
                return Err("binding".into());
            };
            b.inspect_ticket(dir, &l.origin, &l.device, key, &check.tool)
                .unwrap_or_else(|_| json!({"state":"unverified"}))
        }
        "development" => json!({"state":"blocked"}),
        _ => return Err("operation".into()),
    };
    result["url"] = json!(url);
    result["key"] = json!(key);
    out["task"] = result;
    if !same_link(dir, l) {
        *out = json!({"state":"changed"});
    }
    Ok(())
}

#[test]
fn original_ticket_only() {
    assert!(valid_key("WI-031"));
    for key in [
        "",
        "WI-",
        "WI-1&ticket=WI-2",
        "WI-2#",
        "A-3/",
        "A-1\n",
        "-3",
    ] {
        assert!(!valid_key(key))
    }
}

use crate::tools::onboarding::{self, Project};

// Resolve one registration on first use, then keep it even if another device
// later has access to more projects. Revocation must never select a fallback.
#[cfg(test)]
pub fn workspace_rows(dir:&Path,rows:Vec<Project>)->onboarding::Result<Vec<Project>>{
    resolve_rows(dir,rows,&[])
}
fn resolve_rows(dir:&Path,mut rows:Vec<Project>,failures:&[onboarding::Issue])->onboarding::Result<Vec<Project>>{
    let linked = load(dir).map_err(|_| "unavailable")?;
    let c = db(dir).map_err(|_| "unavailable")?;
    let tx = c.unchecked_transaction().map_err(|_| "unavailable")?;
    let scope = hub_scope(&tx).map_err(|_| "unavailable")?;
    if scope.as_deref() == Some("") { return Err("unconfigured"); }
    tx.execute_batch("CREATE TABLE IF NOT EXISTS deck_registration(id INTEGER PRIMARY KEY, origin TEXT NOT NULL, device TEXT NOT NULL, workspace TEXT NOT NULL)").map_err(|_| "unavailable")?;
    let saved: Option<(String,String,String)> = tx.query_row("SELECT origin,device,workspace FROM deck_registration WHERE id=1", [],
        |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|_| "unavailable")?;
    if let Some((origin,device,workspace)) = &saved {
        let visible=rows.iter().any(|p|p.origin==*origin && p.device_id==*device && (workspace.is_empty() || p.workspace_id==*workspace));
        rows.retain(|p| p.origin == *origin && p.device_id == *device && (workspace.is_empty() || p.workspace_id == *workspace) && p.business_access);
        if rows.is_empty() {
            if visible{return Err("restricted")}
            return Err(onboarding::missing_reason(failures,Some((origin,device,workspace))));
        }
    } else {
        if let Some(origin) = scope.as_deref().or_else(|| linked.as_ref().map(|l| l.origin.as_str())) {
            rows.retain(|p| p.origin == origin);
        }
        if rows.is_empty(){return Err(onboarding::missing_reason(failures,None))}
        if !rows.iter().any(|p| p.business_access) { return Ok(rows); }
        rows.retain(|p| p.business_access);
        let first = &rows[0];
        if rows.iter().any(|p| p.workspace_id != first.workspace_id || p.origin != first.origin) {
            return Err("changed");
        }
        let mut counts = std::collections::BTreeMap::new();
        for p in &rows {
            let count = counts.entry(p.device_id.clone()).or_insert((0usize,0usize));
            count.0 += 1;
            count.1 += usize::from(!p.use_device_flag);
        }
        let device = counts.into_iter().max_by_key(|(_,counts)| *counts).ok_or("changed")?.0;
        rows.retain(|p| p.device_id == device);
    }
    let row = rows.first().ok_or("empty")?;
    if saved.as_ref().is_none_or(|s| s.2.is_empty()) {
        tx.execute("INSERT OR REPLACE INTO deck_registration VALUES(1,?,?,?)",
            [&row.origin,&row.device_id,&row.workspace_id]).map_err(|_| "changed")?;
    }
    tx.commit().map_err(|_| "changed")?;
    Ok(rows)
}

pub fn workspace_catalog(dir: &Path, thread: &str) -> onboarding::Result<Vec<Project>> {
    if deck_hub(dir).map_err(|_| "unavailable")?.as_deref() == Some("") { return Err("unconfigured"); }
    let live=onboarding::catalog(thread)?;
    let mut rows=match resolve_rows(dir,live.routes.clone(),&live.failures){
        Err("unavailable"|"offline") if !live.routes.is_empty() && onboarding::relocation::resume_pending(dir,&live.routes)? => resolve_rows(dir,live.routes,&live.failures)?,
        result=>result?,
    };
    if let Some(anchor) = rows.iter().find(|p| p.business_access && p.access_pending) {
        anchor.verify(thread, true)?;
        let now=onboarding::catalog(thread)?;
        rows=resolve_rows(dir,now.routes,&now.failures)?;
        if rows.iter().any(|p| p.access_pending) { return Err("pending"); }
    }
    Ok(rows)
}

pub(crate) fn still_current(dir: &Path, row: &Project) -> bool {
    db(dir).and_then(|c| Ok(c.query_row("SELECT EXISTS(SELECT 1 FROM deck_registration WHERE id=1 AND origin=? AND device=? AND workspace=?)",
        [&row.origin,&row.device_id,&row.workspace_id], |r| r.get::<_,bool>(0))?)).unwrap_or(false)
}

#[test]
fn business_catalog_stays_on_one_registration_until_disconnect() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let d = dir.path();
    let row = |device: &str, project: &str| Project {device_id:device.into(),project_id:project.into(),
        origin:"https://h.test".into(),workspace_id:"one".into(),business_access:true,access_pending:false,use_device_flag:true,name:None};
    let rows = workspace_rows(d,vec![row("a","p"),row("b","p"),row("b","q")]).unwrap();
    assert_eq!(rows.len(),2);
    assert!(rows.iter().all(|r| r.device_id=="b"));
    assert_eq!(workspace_rows(d,vec![row("b","new")]).unwrap()[0].project_id,"new");
    assert_eq!(workspace_rows(d,vec![row("a","p")]),Err("unavailable"));
    for (reason,expected) in [("timeout","offline"),("unauthorized","restricted"),("credential_inactive","inactive")] {
        let failures:Vec<onboarding::Issue>=serde_json::from_value(serde_json::json!([
            {"origin":"https://h.test","device_id":"b","workspace_id":"one","reason":reason},
            {"origin":"https://h.test","device_id":"c","reason":"timeout"}
        ]))?;
        assert_eq!(resolve_rows(d,vec![row("a","p")],&failures),Err(expected));
        assert!(still_current(d,&rows[0]));
    }
    let mut revoked = row("b","p");
    revoked.business_access=false;
    assert_eq!(workspace_rows(d,vec![revoked]),Err("restricted"));
    set_deck_hub(d,"",None)?;
    assert!(!still_current(d,&rows[0]));
    assert_eq!(workspace_rows(d,vec![row("b","p")]),Err("unconfigured"));
    Ok(())
}

fn route_error(reason: &str) -> Value {
    json!({"state":match reason {
        "inactive" | "restricted" => "business_denied",
        "client" | "unsupported" => "client",
        "offline" => "offline",
        "pending" => "pending",
        "changed" => "changed",
        "unconfigured" => "unpaired",
        _ => "unavailable",
    }})
}

pub fn read(dir: &Path, q: Query, pin: Option<[u8; 32]>, picked: Option<PathBuf>) -> Result<Value> {
    let check = q.check.clone();
    if q.task.is_some() && (check.is_none() || q.device.is_none()) {
        return Err("explicit target required".into());
    }
    if check.is_some()
        && (q.choice.is_some() || picked.is_some() || q.locate || q.project.is_none())
    {
        return Err("diagnosis is read only".into());
    }
    if deck_hub(dir)?.as_deref() == Some("") { return Ok(json!({"state":"unpaired"})); }
    let link = load(dir)?;
    let c = db(dir)?;
    let pinned = c.table_exists(None,"deck_registration")? && c.query_row("SELECT EXISTS(SELECT 1 FROM deck_registration WHERE id=1)",[],|r| r.get::<_,bool>(0))?;
    drop(c);
    let catalog = onboarding::thread().and_then(|thread| workspace_catalog(dir, &thread));
    let rows = match catalog {
        Ok(rows) => rows,
        Err("unconfigured") if !pinned => vec![],
        Err(reason) => return Ok(route_error(reason)),
    };
    let unified = rows.first().filter(|row| row.business_access);
    let instance = id()?;
    let (origin, device, projects) = if let Some(row) = unified {
        (row.origin.clone(), row.device_id.clone(), rows.iter().map(|r| r.project_id.clone()).collect::<Vec<_>>())
    } else {
        if pinned { return Ok(route_error("inactive")); }
        let Some(l) = &link else { return Ok(json!({"state":"unpaired"})); };
        let projects: Vec<String> = match l.call(&instance, &l.root, "projects", json!({})) {
            Ok(v) => serde_json::from_value(v)?,
            Err(e) => return Ok(error(e)),
        };
        (l.origin.clone(),l.device.clone(),projects.into_iter().filter(|p| target(&format!("https://local.invalid/?project={p}")).is_ok() && p.len()==36).collect())
    };
    if q.device.as_ref().is_some_and(|id| id != &device) { return Ok(route_error("changed")); }
    let receiver = link.as_ref().filter(|l| l.origin == origin);
    let current = || unified.map_or_else(|| receiver.is_some_and(|l| same_link(dir,l)), |r| still_current(dir,r));
    if !current() { return Ok(route_error("changed")); }
    let mut out = json!({"state":"listed","origin":origin,"device":device,"projects":projects,"business":unified.is_some(),"receiver":receiver.is_some()});
    let Some(p) = q.project.as_deref() else { return Ok(out); };
    if !projects.iter().any(|id| id == p) { return Ok(json!({"state":"denied"})); }
    let fetch = || -> std::result::Result<Value,Value> {
        if !current() { return Err(route_error("changed")); }
        if unified.is_some() {
            return rows.iter().find(|r| r.project_id == p).ok_or_else(|| route_error("changed"))?
                .business_summary().map_err(route_error);
        }
        let l = receiver.ok_or_else(|| route_error("changed"))?;
        l.call(&instance, p, "project-summary", json!({})).map_err(error)
    };
    let s = match fetch() {
        Err(err) => {
            if !current() { return Ok(route_error("changed")); }
            if unified.is_some() { return Ok(err); }
            out["state"] = err["state"].clone();
            if out["state"] == "denied" { out["state"] = json!("summary_denied"); }
            if out["state"] == "unsupported" && let (Some(check),Some(l)) = (&check,receiver) {
                inspect(dir, l, p, &mut out, check, q.task.as_deref())?;
            }
            return Ok(out);
        }
        Ok(v) => match safe_summary(v, p) {
            Ok(s) => s,
            Err(_) => return Ok(json!({"state":"unsupported"})),
        },
    };
    if !current() { return Ok(route_error("changed")); }
    if check.is_some() && receiver.is_none() { return Ok(json!({"state":"receiver_required"})); }
    out["summary"] = json!(s);
    out["state"] = json!("ready");
    out["board"] = json!(format!("{}/app/#board?project={p}", origin));
    let Some(repo) = &s.repository else {
        out["match"] = json!("no_repository");
        if let Some(check) = &check {
            inspect(dir, receiver.ok_or("receiver")?, p, &mut out, check, q.task.as_deref())?;
            if !current() {
                return Ok(json!({"state":"changed"}));
            }
        }
        return Ok(out);
    };
    let k = key(&origin, &device, p, repo);
    let existing = remembered(dir, &k)?;
    let explicit = picked.is_some() || q.choice.is_some();
    let mut candidate = picked.or(existing);
    out["match"] = json!("unchecked");
    if (q.locate && (candidate.is_none() || unified.is_none())) || q.choice.is_some() {
        let view = if unified.is_some() {
            trees::matching_main(dir, &repo.full_name)?
        } else { trees::query(dir)? };
        let rows = list(&view, &repo.full_name);
        out["partial"] = view["partial"].clone();
        if unified.is_some() && candidate.is_none() && rows.len() == 1 && q.choice.is_none() && view["partial"] != true {
            candidate = rows[0]["path"].as_str().map(PathBuf::from);
        }
        if let Some(choice) = q.choice {
            let Some(row) = rows.iter().find(|r| r["id"] == choice) else {
                return Ok(json!({"state":"changed"}));
            };
            candidate = row["path"].as_str().map(PathBuf::from);
        }
        out["match"] = json!(match rows.len() {
            0 => "missing",
            1 => "candidate",
            _ => "ambiguous",
        });
        out["candidates"] = json!(rows);
    }
    if let Some(path) = candidate {
        let local = || {
            crate::worktrees::project_origin(&path)
                .is_some_and(|n| n.eq_ignore_ascii_case(&repo.full_name))
        };
        let verified =
            local() && pulls::repository_id(&repo.full_name, pin) == Some(repo.id) && local();
        out["match"] = json!(if verified { "verified" } else { "unverified" });
        if verified {
            out["directory"] = json!(path)
        }
    }
    if let Some(check) = &check {
        inspect(dir, receiver.ok_or("receiver")?, p, &mut out, check, q.task.as_deref())?;
    }
    if check.is_some()
        || q.locate
        || explicit
        || out["match"] == "verified"
        || out["match"] == "unverified"
    {
        let latest = match fetch() {
            Ok(v) => v,
            Err(e) => return Ok(e),
        };
        if !current()
            || safe_summary(latest, p)
                .ok()
                .is_none_or(|v| json!(v) != out["summary"])
        {
            return Ok(json!({"state":"changed"}));
        }
        if (explicit || unified.is_some() && q.locate) && let Some(path) = out["directory"].as_str() {
            remember(dir, &k, Path::new(path))?
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection_scopes_and_forks() -> Result<()> {
        let mut v = json!({"schema_version":1,"project_id":"p","name":"Demo","repository":null,"policy":null,"instruction_revision":7,"private":"secret"});
        let s = safe_summary(v.clone(), "p")?;
        assert!(s.repository.is_none() && !json!(s).to_string().contains("secret"));
        assert!(safe_summary(v.clone(), "another").is_err());
        v["repository"] = json!({"provider":"github","id":9,"full_name":"a/demo","target":"main","binding_revision":2});
        let r = safe_summary(v, "p")?.repository.unwrap();
        let mut link = Link {
            doctor: Default::default(),
            origin: "https://h.test".into(),
            device: id()?,
            root: id()?,
            token: "hidden".into(),
            development: None,
            additional: Vec::new(),
            merge_policy: Default::default(),
        };
        let tmp = tempfile::tempdir()?;
        let k = key(&link.origin, &link.device, "p", &r);
        remember(tmp.path(), &k, tmp.path())?;
        assert_eq!(remembered(tmp.path(), &k)?.unwrap(), tmp.path());
        assert_ne!(k, key(&link.origin, &link.device, "b", &r));
        link.device = id()?;
        assert_ne!(k, key(&link.origin, &link.device, "p", &r));
        let view = json!({"items":[{"github":"A/Demo","path":"one","id":"a"},{"github":"a/demo","path":"two","id":"b"},{"github":"fork/demo","path":"fork","id":"c"}]});
        assert_eq!(list(&view, "a/demo").len(), 2);
        Ok(())
    }
    #[test]
    #[ignore = "explicit read-only paired device"]
    fn paired_summary() -> Result<()> {
        let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
            .join("app.wumode.desktop.preview");
        let p = std::env::var("DECK_TEST_PROJECT")?;
        let out = read(
            &dir,
            Query {
                project: Some(p.clone()),
                ..Default::default()
            },
            None,
            None,
        )?;
        eprintln!(
            "state {} count {} selected {} summary {}",
            out["state"],
            out["projects"].as_array().map_or(0, Vec::len),
            out["projects"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| *v == p)),
            out["summary"].is_object()
        );
        assert!(matches!(
            out["state"].as_str(),
            Some("ready" | "denied" | "unsupported")
        ));
        Ok(())
    }
}

#[test]
fn root_identity_uses_origin_not_folder_name() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let run = |args: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .current_dir(dir.path())
                .args(args)
                .output()
                .unwrap()
                .status
                .success()
        )
    };
    run(&["init", "-b", "main"]);
    for url in [
        "https://github.com/team/demo",
        "git@github.com:team/demo.git",
        "ssh://git@github.com/team/demo.git",
    ] {
        run(&["config", "remote.origin.url", url]);
        assert_eq!(
            crate::worktrees::project_origin(dir.path()).as_deref(),
            Some("team/demo")
        );
    }
    run(&[
        "config",
        "--add",
        "remote.origin.url",
        "https://github.com/fork/demo.git",
    ]);
    assert!(crate::worktrees::project_origin(dir.path()).is_none());
    Ok(())
}
