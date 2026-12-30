//! Finite stdin session, without a WebView, timer jobs or new grants.
//! Reads delegate to the same projections as the desktop. Sensitive requests
//! never accept an arbitrary path, program, PID, shell command or provider URL.
use super::*;
use serde_json::{Value, json};
use wumode_core::service::{self as wire, Reply};
const ACTIONS: &[&str] = &[
    "status",
    "capabilities",
    "workspace_trees",
    "workspace_sessions",
    "workspace_hub",
    "task_context",
    "workspace_access",
    "instances",
    "usage",
    "repair_agent",
    "repair_turn",
    "repair_select",
    "waza_preferences",
    "waza_configure",
    "storage_roots",
    "storage_scan",
    "storage_status",
    "storage_cancel",
    "storage_space",
    "storage_duplicates",
    "storage_verify",
    "cleanup_holds",
    "cleanup_hold",
    "cleanup_restore",
    "cleanup_cache",
    "cleanup_cache_apply",
    "storage_snapshots",
    "resources_processes",
    "resources_docker",
    "resources_models",
    "resources_resident",
    "resources_unload",
    "resources_stop",
    "resources_provider",
    "resources_check",
    "resources_configure",
];

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    action: String,
    epoch: u64,
    choice: Option<[u8; 16]>,
    job: Option<u64>,
    offset: Option<u32>,
    scan: Option<i64>,
    process: Option<wumode_core::processes::Selection>,
    model: Option<wumode_core::resident::Resident>,
    revision: Option<u32>,
    selection: Option<String>,
    cache: Option<wumode_core::cache::Kind>,
    entry: Option<i64>,
    hold: Option<i64>,
    turn: Option<model_settings::repair::agent::Turn>,
    repair: Option<model_settings::repair::Change>,
    waza: Option<waza_library::Prefs>,
}
// A provider selection references a saved catalog row, never a URL or secret.
fn provider_id(p: &Preference) -> wumode_core::Result<String> {
    use sha2::{Digest, Sha256};
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(p)?)))
}
fn provider_view(dir: &std::path::Path) -> wumode_core::Result<Value> {
    let saved = serde_json::to_value(model_settings::read(dir, Use::Default)?)?;
    let catalog = model_settings::catalog(dir, None)?
        .into_iter()
        .map(|p| {
            let v = serde_json::to_value(&p)?;
            Ok(json!({"selection":provider_id(&p)?,"protocol":v["protocol"],"model":v["model"]}))
        })
        .collect::<wumode_core::Result<Vec<_>>>()?;
    Ok(
        json!({"revision":saved["revision"],"invalid":saved["invalid"],"protocol":saved["preference"]["protocol"],"model":saved["preference"]["model"],"catalog":catalog}),
    )
}
fn confirmed(message: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title("WuMode Deck")
        .set_description(message)
        .set_buttons(rfd::MessageButtons::OkCancel)
        .show()
        == rfd::MessageDialogResult::Ok
}
fn live(d: &Desktop, epoch: u64) -> bool {
    d.job.lock().is_ok_and(|j| {
        !j.paused
            && !j.quitting
            && j.service
                .bound_status(format!(r#"{{"action":"status","epoch":{epoch}}}"#).as_bytes())
    })
}
fn data(d: &Arc<Desktop>, q: Query) -> wumode_core::Result<Value> {
    let dir = &d.dir;
    let active = || live(d, q.epoch);
    let page = matches!(
        q.action.as_str(),
        "storage_space"
            | "storage_duplicates"
            | "resources_models"
            | "storage_verify"
            | "cleanup_hold"
    );
    if (q.turn.is_some() != (q.action == "repair_turn")) || (q.repair.is_some() != (q.action == "repair_select")) || (q.waza.is_some() != (q.action == "waza_configure"))
        || (q.choice.is_some()
            != matches!(
                q.action.as_str(),
                "storage_scan" | "cleanup_hold" | "cleanup_restore"
            ))
        || (q.entry.is_some() != (q.action == "cleanup_hold"))
        || (q.hold.is_some() != (q.action == "cleanup_restore"))
        || (q.cache.is_some()
            != matches!(q.action.as_str(), "cleanup_cache" | "cleanup_cache_apply"))
        || (q.job.is_some() != (q.action == "storage_cancel"))
        || (q.process.is_some() != (q.action == "resources_stop"))
        || (q.model.is_some() != (q.action == "resources_unload"))
        || (q.revision.is_some()
            != matches!(q.action.as_str(), "resources_check" | "resources_configure"))
        || (q.selection.is_some() != (q.action == "resources_configure"))
        || (!page && (q.offset.is_some() || q.scan.is_some()))
    {
        return Err("invalid_request".into());
    }
    match q.action.as_str() {
        "repair_turn" => model_settings::repair::agent::run(dir,q.turn.ok_or("invalid_request")?,active),
        "repair_agent" => Ok(serde_json::to_value(model_settings::repair::status(dir)?)?),
        "repair_select" => {
            if !active() { return Err("denied".into()); }
            let change = q.repair.ok_or("invalid_request")?;
            // CLI can narrow the scope or select a route, never self-approve.
            Ok(serde_json::to_value(model_settings::repair::update(dir, change, || false)?)?)
        }
        "waza_preferences" | "waza_configure" => {
            if let Some(p) = q.waza {
                if !confirmed(&format!(
                    "Save local Waza preferences?\n{}",
                    serde_json::to_string_pretty(&p)?
                )) || !active()
                {
                    return Err("denied".into());
                }
                waza_library::write(dir, p)?;
            }
            Ok(serde_json::to_value(waza_library::read(dir))?)
        }
        "usage" => Ok(meter::local(d, &json!({"action":"list"}))?),
        "cleanup_cache" | "cleanup_cache_apply" => {
            use wumode_core::{cache, cleanup};
            let kind = q.cache.ok_or("invalid_request")?;
            let _guard = d.candidates.try_lock().map_err(|_| "busy")?;
            let permitted = || cleanup::cache_permitted(dir, kind).unwrap_or(false);
            let available = || {
                active()
                    && d.job
                        .lock()
                        .is_ok_and(|j| !j.delegated() && !j.pending_work())
            };
            let image = worker_image()?;
            if !available() {
                return Err("busy".into());
            }
            if q.action == "cleanup_cache" {
                return Ok(
                    json!({"preview":cache::preview(kind,&image,available)?,"permitted":permitted()}),
                );
            }
            if !permitted() {
                return Err("denied".into());
            }
            let receipt = cache::apply(kind, &image, available, |msg| {
                available() && confirmed(msg) && permitted()
            })?
            .ok_or("denied")?;
            Ok(json!(receipt))
        }
        "cleanup_holds" => Ok(json!(wumode_core::cleanup::records(dir)?.holds)),
        "cleanup_restore" | "cleanup_hold" => {
            use wumode_core::cleanup;
            let _guard = d.candidates.try_lock().map_err(|_| "busy")?;
            let allowed = || {
                active()
                    && d.job
                        .lock()
                        .is_ok_and(|j| !j.delegated() && !j.pending_work())
            };
            if !allowed() {
                return Err("busy".into());
            }
            let id = q.choice.ok_or("invalid_request")?;
            let grant = wumode_core::saved::authorize(dir, id, false, |path| {
                confirmed(&format!(
                    "Review a reversible file operation under {path:?}?"
                ))
            })?;
            let root = std::path::PathBuf::from(grant.ranges().first().ok_or("missing")?);
            let image = worker_image()?;
            let hold = if let Some(h) = q.hold {
                let row = cleanup::records(dir)?
                    .holds
                    .into_iter()
                    .find(|r| r.id == h)
                    .ok_or("stale_target")?;
                if !confirmed(&format!(
                    "Restore hold {h} under {root:?}, file {:?}?",
                    row.relative
                )) || !allowed()
                {
                    return Err("denied".into());
                }
                cleanup::restore(dir, &root, h, &image)?;
                h
            } else {
                let scan = q.scan.ok_or("invalid_request")?;
                if q.offset.is_some() || wire::last(dir)?.is_none_or(|s| s.id != scan) {
                    return Err("stale_target".into());
                }
                let preview = cleanup::Preview::inspect(dir, &root, scan)?;
                let entry = q.entry.ok_or("invalid_request")?;
                let row = preview
                    .rows
                    .iter()
                    .find(|r| r.entry == entry)
                    .ok_or("stale_target")?;
                let indexed = wumode_core::map_file(dir, scan, &row.relative)?;
                if !indexed.duplicate || indexed.entry != entry {
                    return Err("stale_target".into());
                }
                if !confirmed(&format!(
                    "Snapshot {scan} marked this as a possible duplicate. Move {:?} ({} bytes) under {root:?} to reversible quarantine? This does not free space.",
                    row.relative, row.bytes
                )) || !allowed()
                {
                    preview.cancel(dir, row)?;
                    return Err("denied".into());
                }
                preview.apply(dir, &image, row)?
            };
            let rows = cleanup::records(dir)?.holds;
            Ok(json!({"hold":hold,"record":rows.iter().find(|r|r.id==hold)}))
        }
        "storage_verify" => {
            let _guard = d.candidates.try_lock().map_err(|_| "busy")?;
            let id = q.scan.ok_or("invalid_request")?;
            if wire::last(dir)?.is_none_or(|s| s.id != id) {
                return Err("stale_target".into());
            }
            let filter = wumode_core::duplicates::Filter {
                id,
                models: false,
                folder: String::new(),
                minimum: 0,
            };
            let report = wumode_core::duplicates::check(
                dir,
                &worker_image()?,
                &filter,
                Arc::new(std::sync::atomic::AtomicBool::new(false)),
                |msg| active() && confirmed(msg) && active(),
                |_| {},
            )?
            .ok_or("denied")?;
            let mut page = report.page(dir, q.offset.unwrap_or_default().into())?;
            // A temporary verification database has different row ids. Return
            // only source index identities, never transient verification ids.
            for item in &mut page.rows {
                item.entry = wumode_core::map_file(dir, id, &item.path)?.entry;
            }
            Ok(json!({"scan":id,"verification":page,"source":"one_time_content_check"}))
        }
        "resources_provider" => provider_view(dir),
        "resources_check" | "resources_configure" => {
            let current = serde_json::to_value(model_settings::read(dir, Use::Default)?)?;
            let revision = q.revision.ok_or("invalid_request")?;
            if current["revision"] != revision || current["invalid"] != false {
                return Err("stale_target".into());
            }
            if let Some(id) = q.selection {
                let p = model_settings::catalog(dir, None)?
                    .into_iter()
                    .find(|p| provider_id(p).as_ref().ok() == Some(&id))
                    .ok_or("stale_target")?;
                let v = serde_json::to_value(&p)?;
                if !confirmed(&format!(
                    "Change the default provider at revision {revision} to {} {} at {}? This changes the destination of future requests.",
                    v["protocol"], v["model"], v["endpoint"]
                )) || !active()
                {
                    return Err("denied".into());
                }
                let expected =
                    model_settings::update_reviewed(dir, Use::Default, revision, Some(p), false)?
                        .ok_or("busy")?;
                let after = serde_json::to_value(model_settings::read(dir, Use::Default)?)?;
                if after != serde_json::to_value(expected)? {
                    return Err("unknown".into());
                }
                provider_view(dir)
            } else {
                let p: Preference = serde_json::from_value(current["preference"].clone())?;
                model_settings::connection::check(dir, p, Some(Use::Default), active, |preview| {
                    active() && confirmed(preview)
                })?;
                if current != serde_json::to_value(model_settings::read(dir, Use::Default)?)? {
                    return Err("stale_target".into());
                }
                Ok(json!({"verified":true,"revision":revision}))
            }
        }
        "resources_resident" | "resources_unload" => {
            if !confirmed("Query local Ollama resident model names, digests and memory once?")
                || !active()
            {
                return Err("denied".into());
            }
            let view = wumode_core::resident::loaded()?;
            if let Some(target) = q.model {
                let idx = view
                    .models
                    .iter()
                    .position(|row| row == &target)
                    .ok_or("stale_target")?;
                let allowed = || active() && d.job.lock().is_ok_and(|j| !j.delegated());
                let result=view.unload(dir,idx,allowed,|row|allowed()&&confirmed(&format!("Unload {:?} ({:?}) from Ollama memory? Confirm other programs are not using it. Files will remain.",row.name,row.digest)))?;
                let after = wumode_core::resident::loaded()?;
                Ok(
                    json!({"result":result,"resident":after.models.iter().any(|r|r.name==target.name&&r.digest==target.digest)}),
                )
            } else {
                Ok(json!(view.models))
            }
        }
        "resources_stop" => {
            let allowed = || {
                active()
                    && d.job
                        .lock()
                        .is_ok_and(|j| !j.delegated() && j.grant.is_none())
            };
            if !allowed()
                || !confirmed("Refresh process identities to review the selected process?")
            {
                return Err("denied".into());
            }
            let snapshot = wumode_core::processes::snapshot(dir, allowed)?;
            let target = q.process.ok_or("invalid_request")?;
            let results = snapshot.stop(dir, std::slice::from_ref(&target), allowed, |names| {
                allowed()
                    && confirmed(&format!(
                        "Stop only these selected processes? Unsaved data may be lost. {names:?}"
                    ))
                    && allowed()
            })?;
            let after = wumode_core::processes::snapshot(dir, allowed)?;
            Ok(
                json!({"results":results,"same_identity_observed":after.analysis_info(&target).is_ok()}),
            )
        }
        "storage_roots" => Ok(json!(wumode_core::saved::list(dir)?)),
        "storage_snapshots" => Ok(json!(
            history(dir)?.into_iter().take(25).collect::<Vec<_>>()
        )),
        "storage_scan" => {
            let id = q.choice.ok_or("choice")?;
            let _lock = d.candidates.try_lock().map_err(|_| "busy")?;
            let grant = wumode_core::saved::authorize(dir, id, false, |path| {
                confirmed(&format!(
                    "Read metadata once in {path:?}? No file contents will be read."
                ))
            })?;
            if !active() {
                return Err("denied".into());
            }
            if !begin_scan(d.clone(), worker_image()?, grant.quick()?, false, Some(id))? {
                return Err("busy".into());
            }
            Ok(json!(d.job.lock().unwrap().scan_job))
        }
        "storage_cancel" => {
            let mut j = d.job.lock().unwrap();
            if j.scan_job.id == 0 || Some(j.scan_job.id) != q.job || j.scan_job.state != "running" {
                return Err("stale_target".into());
            }
            let g = j.active_scan().ok_or("no job")?;
            if !j.cancel_scan(g) {
                return Err("cancel failed".into());
            }
            j.scan_job.state = "cancelling";
            Ok(json!(j.scan_job))
        }
        "storage_status" => {
            let last = wire::last(dir)?;
            let j = d.job.lock().unwrap();
            Ok(json!({"job":j.scan_job,"last":last}))
        }
        "storage_space" | "storage_duplicates" | "resources_models" => {
            let scan = wire::last(dir)?.ok_or("no complete snapshot")?.id;
            if q.scan.is_some_and(|id| id != scan) || q.offset.is_some() && q.scan.is_none() {
                return Err("stale_target".into());
            }
            let offset = q.offset.unwrap_or_default();
            let rows = if q.action == "storage_space" {
                json!(wumode_core::space_page(dir, scan, "", "", false, offset)?)
            } else {
                json!(wumode_core::selected_page(
                    dir,
                    scan,
                    "",
                    offset,
                    q.action == "resources_models",
                    (q.action == "storage_duplicates").then_some(1)
                )?)
            };
            Ok(json!({"scan":scan,"offset":offset,"rows":rows,"source":"inventory"}))
        }
        "resources_processes" => {
            if !confirmed("Read local process names, ports and memory once?") || !active() {
                return Err("denied".into());
            }
            let mut v = serde_json::to_value(wumode_core::processes::snapshot(dir, active)?)?;
            v.as_object_mut().ok_or("invalid")?.remove("history");
            Ok(v)
        }
        "resources_docker" => {
            if !confirmed("Read local Docker inventory once? No remote access or cleanup.")
                || !active()
            {
                return Err("denied".into());
            }
            let mut v = wumode_core::tools::docker::inventory(active)?;
            v.load_protection(dir)?;
            let mut v = serde_json::to_value(v)?;
            for item in v["rows"].as_array_mut().ok_or("invalid")? {
                if let Some(row) = item.as_object_mut() {
                    row.remove("id");
                    row.remove("references");
                }
            }
            Ok(v)
        }
        _ => Err("unsupported".into()),
    }
}
fn frame(d: &Arc<Desktop>, raw: &[u8]) -> Reply {
    let mut status = service::local_frame(d, br#"{"action":"capabilities"}"#);
    let Ok(v) = serde_json::from_slice::<Value>(raw) else {
        status.code = "invalid_request";
        return status;
    };
    let action = v["action"].as_str().unwrap_or("");
    if action == "start"
        || matches!(
            action,
            "status"
                | "capabilities"
                | "workspace_trees"
                | "workspace_sessions"
                | "workspace_hub"
                | "instances"
                | "task_context"
                | "workspace_access"
        )
    {
        let mut reply = service::local_frame(d, raw);
        reply.actions = ACTIONS;
        return reply;
    }
    status.actions = ACTIONS;
    let Ok(q) = serde_json::from_slice::<Query>(raw) else {
        status.code = "invalid_request";
        return status;
    };
    if !ACTIONS.contains(&action) || !live(d, q.epoch) {
        status.code = "stale_endpoint";
        return status;
    }
    let epoch = q.epoch;
    match data(d, q) {
        Ok(value) if live(d, epoch) => status.workspace = Some(value),
        Ok(_) => status.code = "stale_endpoint",
        Err(e) => {
            status.code = match e.to_string().as_str() {
                "denied" => "denied",
                "stale_target" => "stale_target",
                "busy" => "busy",
                "invalid_request" => "invalid_request",
                _ => "unavailable",
            }
        }
    }
    status
}
const DOCTOR_ACTIONS:&[&str]=&["start","repair_agent","repair_select","repair_turn"];
fn doctor_frame(d:&Arc<Desktop>,raw:&[u8])->Reply{
    // Reject unrelated actions before routing, even with a valid epoch.
    let allowed=serde_json::from_slice::<Value>(raw).ok()
        .and_then(|v| v["action"].as_str().map(|name|DOCTOR_ACTIONS.contains(&name)))==Some(true);
    let mut reply=frame(d, if allowed {raw} else {b"{}"});
    reply.actions=DOCTOR_ACTIONS;
    reply
}
pub(super) fn serve_doctor(d:Arc<Desktop>)->std::io::Result<()>{
    wire::serve(std::io::stdin().lock(),std::io::stdout().lock(),|raw|doctor_frame(&d,raw))
}
pub(super) fn serve(d: Arc<Desktop>) -> std::io::Result<()> {
    let r = wire::serve(std::io::stdin().lock(), std::io::stdout().lock(), |raw| {
        frame(&d, raw)
    });
    if let Ok(mut j) = d.job.lock() {
        if let Some(g) = j.active_scan() {
            j.cancel_scan(g);
        }
    }
    r
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waza_prefs_need_a_current_authorized_endpoint() {
        let dir = tempfile::tempdir().unwrap();
        let d = Arc::new(Desktop::local(dir.path().into()));
        let epoch = frame(&d, br#"{"action":"start"}"#).epoch;
        for v in [
            json!({"action":"waza_preferences","epoch":epoch+1}),
            json!({"action":"waza_configure","epoch":epoch}),
            json!({"action":"waza_preferences","epoch":epoch,"waza":waza_library::Prefs::default()}),
        ] {
            let r = frame(&d, &serde_json::to_vec(&v).unwrap());
            assert!(r.workspace.is_none());
        }
        let r = frame(
            &d,
            &serde_json::to_vec(&json!({"action":"waza_preferences","epoch":epoch})).unwrap(),
        );
        assert_eq!(r.workspace.unwrap()["muted"], true);
    }
    #[test]
    fn refuse_stale_or_unscoped_changes() {
        let dir = tempfile::tempdir().unwrap();
        let d = Arc::new(Desktop::local(dir.path().into()));
        let epoch = frame(&d, br#"{"action":"start"}"#).epoch;
        for mut v in [
            json!({"action":"resources_stop","pid":123}),
            json!({"action":"resources_configure","revision":0,"endpoint":"other"}),
            json!({"action":"resources_configure","revision":999,"selection":"missing"}),
            json!({"action":"cleanup_hold","entry":123,"scan":1}),
            json!({"action":"cleanup_restore","hold":2}),
            json!({"action":"cleanup_cache_apply","cache":"arbitrary"}),
            json!({"action":"resources_unload","model":{"name":"only"}}),
            json!({"action":"storage_space","scan":1,"offset":34}),
            json!({"action":"storage_verify","scan":1}),
            json!({"action":"workspace_access","target":{"project_id":"untrusted"}}),
            json!({"action":"workspace_pulls_shared"}),
        ] {
            v["epoch"] = json!(epoch);
            let r = frame(&d, &serde_json::to_vec(&v).unwrap());
            assert_ne!(r.code, "ok", "{v}");
            assert!(r.workspace.is_none());
        }
    }
    #[test]
    #[ignore = "Needs separate owner consent for a real isolated Codex repair"]
    fn doctor_fixture() {
        use model_settings::repair::{Action,Change,update};
        assert_eq!(std::env::var("DOCTOR_ISOLATED_CODEX").as_deref(),Ok("0.175.0"));
        let root=tempfile::tempdir().unwrap();
        let d=Arc::new(Desktop::local(root.path().into()));
        for (i,action) in [Action::Codex,Action::AllowDay].into_iter().enumerate(){
            let view=update(&d.dir,Change{request_id:[1+i as u8;16],revision:i as u32,action},||true).unwrap();
            assert_eq!(view.version,Some("0.175.0"));
        }
        serve_doctor(d.clone()).unwrap();
        update(&d.dir,Change{request_id:[3;16],revision:2,action:Action::Revoke},||false).unwrap();
    }
    #[test]
    fn narrow_protocol() {
        let temp=tempfile::tempdir().unwrap();
        let host=Arc::new(Desktop::local(temp.path().into()));
        let start=doctor_frame(&host,br#"{"action":"start"}"#);
        assert_eq!(start.code,"ok");
        assert!(!start.actions.contains(&"storage_roots"));
        let raw=json!({"action":"storage_roots","epoch":start.epoch});
        assert_ne!(doctor_frame(&host,&serde_json::to_vec(&raw).unwrap()).code,"ok");
        let dir = tempfile::tempdir().unwrap();
        let d = Arc::new(Desktop::local(dir.path().into()));
        let epoch = frame(&d, br#"{"action":"start"}"#).epoch;
        let ask = |v: Value| frame(&d, &serde_json::to_vec(&v).unwrap());
        assert_eq!(
            ask(json!({"action":"storage_status","epoch":epoch+1})).code,
            "stale_endpoint"
        );
        assert_eq!(
            ask(json!({"action":"storage_scan","epoch":epoch,"path":"C:/"})).code,
            "invalid_request"
        );
        assert_ne!(
            ask(json!({"action":"storage_cancel","epoch":epoch,"job":1})).code,
            "ok"
        );
        assert_eq!(
            ask(json!({"action":"storage_roots","epoch":epoch})).code,
            "ok"
        );
        assert_ne!(
            ask(json!({"action":"workspace_pulls","epoch":epoch})).code,
            "ok"
        );
    }
}
