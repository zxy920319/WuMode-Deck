//! An assistant device is distinct from the project CLI device. Never copy a
//! grant between them. The caller must first verify the selected Hub via CLI.
use super::*;
use rusqlite::OptionalExtension;
#[cfg(test)]
pub(crate) fn setup(dir: &Path, root: &str, old: &str, target: &str, endpoint: &str) -> Result<()> {
    use crate::model_settings::{Preference, update};
    assert!(endpoint.starts_with("http://127.0.0.1:"));
    automation::fixture::set_loopback(target);
    let link = json!({"origin":old,"root":root,"device":id()?,"token":"a".repeat(64)});
    db(dir)?.execute(
        "INSERT INTO assistant_link VALUES(1,?)",
        [local_data(entropy(), &serde_json::to_vec(&link)?, true)?],
    )?;
    update(
        dir,
        Use::Default,
        0,
        Some(Preference {
            protocol: Protocol::Ollama,
            endpoint: endpoint.into(),
            model: "fixture".into(),
            credential: Credential::Anonymous,
            timeout_seconds: 30,
        }),
    )?;
    Ok(())
}

#[cfg(test)]
pub(crate) fn receive(dir: &Path) -> Result<()> {
    let mut receiver = Receiver::default();
    receiver.tick(dir, || true)?;
    if let Some(job) = receiver.job.take() {
        job.join().unwrap()
    }
    assert_eq!(receiver.leases.len(), 1);
    Ok(())
}
pub(crate) static ROUTE: Mutex<()> = Mutex::new(());

pub(crate) struct Change {
    original: Vec<u8>,
    updated: Vec<u8>,
}

pub(crate) fn prepare(
    dir: &Path,
    project: &str,
    source: &str,
    target: &str,
) -> Result<(Option<Change>, &'static str)> {
    let raw: Option<Vec<u8>> = db(dir)?
        .query_row("SELECT sealed FROM assistant_link WHERE id=1", [], |r| {
            r.get(0)
        })
        .optional()?;
    let Some(original) = raw else {
        return Ok((None, "not_configured"));
    };
    let mut link: Link = serde_json::from_slice(&local_data(entropy(), &original, false)?)?;
    if link.root != project || (link.origin != source && link.origin != target) {
        return Ok((None, "different_binding"));
    }
    let changed = link.origin != target;
    link.origin = target.to_owned();
    let projects: Vec<String> =
        serde_json::from_value(link.call(&id()?, project, "projects", json!({}))?)?;
    if !projects.iter().any(|id| id == project) {
        return Err("missing project".into());
    }
    if !changed {
        return Ok((None, "unchanged"));
    }
    let updated = local_data(entropy(), &serde_json::to_vec(&link)?, true)?;
    Ok((Some(Change { original, updated }), "verified_preview"))
}

// A CLI move must not switch the user's chosen device, workspace or another Hub.
pub(crate) fn check_scope(
    c: &rusqlite::Connection,
    p: &crate::tools::onboarding::Project,
    source: &str,
    target: &str,
) -> Result<()> {
    let scope = hub_scope(c)?;
    if scope.as_deref().is_some_and(|s| s != source && s != target) {
        return Err("changed".into());
    }
    let saved: Option<(String, String, String)> = if c.table_exists(None, "deck_registration")? {
        c.query_row(
            "SELECT origin,device,workspace FROM deck_registration WHERE id=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
    } else {
        None
    };
    if let Some((origin, device, workspace)) = saved {
        if (origin != source && origin != target)
            || device != p.device_id
            || (!workspace.is_empty() && workspace != p.workspace_id)
            || !p.business_access
        {
            return Err("changed".into());
        }
    }
    Ok(())
}

// The caller commits the routing hint in this same transaction.
pub(crate) fn commit(
    tx: &rusqlite::Transaction,
    p: &crate::tools::onboarding::Project,
    source: &str,
    change: Option<Change>,
) -> Result<()> {
    check_scope(tx, p, source, &p.origin)?;
    if tx.table_exists(None, "deck_registration")? {
        tx.execute("UPDATE deck_registration SET origin=?1,workspace=?2 WHERE id=1 AND origin=?3 AND device=?4",
            [&p.origin, &p.workspace_id, source, &p.device_id])?;
    }
    if tx.table_exists(None, "deck_hub")? {
        tx.execute(
            "UPDATE deck_hub SET origin=? WHERE id=1 AND origin=?",
            [p.origin.as_str(), source],
        )?;
    }
    if let Some(change) = change {
        if tx.execute(
            "UPDATE assistant_link SET sealed=? WHERE id=1 AND sealed=?",
            [change.updated, change.original],
        )? != 1
        {
            return Err("binding changed".into());
        }
    }
    Ok(())
}

pub(crate) fn reset_status() {
    if let Ok(mut status) = STATUS.lock() {
        *status = None;
    }
}

pub(crate) fn health(dir: &Path, project: &str, origin: &str) -> Result<Value> {
    let Some(link) = load(dir)? else {
        return Ok(json!({"receiver":"not_configured","permission":"not_configured"}));
    };
    if link.root != project || link.origin != origin {
        return Ok(json!({"receiver":"different_binding","permission":"different_binding"}));
    }
    let permission = match link.for_project(project).or(link.development.as_ref()) {
        Some(b) if b.project != project => "different_binding",
        Some(b) if b.advertised().is_some() => "verified",
        Some(_) => "unavailable",
        None => "not_configured",
    };
    let status = STATUS.lock().map_err(|_| "busy")?;
    let receiver = match status
        .as_ref()
        .filter(|s| s.device == link.device && s.at.elapsed().as_secs() < 30)
    {
        Some(s) if s.failure == Some("unconfirmed") => "restricted",
        Some(s) if s.failure.is_some() => "unavailable",
        Some(s) if s.root_registered => "registered",
        _ => "checking",
    };
    Ok(json!({"receiver":receiver,"permission":permission}))
}

#[cfg(test)]
pub(crate) fn restart(dir: &Path, target: &str) -> Result<()> {
    automation::fixture::set_loopback(target);
    assert_eq!(load(dir)?.unwrap().origin, target);
    assert_eq!(local_model(dir)?.name, "fixture");
    receive(dir)
}
