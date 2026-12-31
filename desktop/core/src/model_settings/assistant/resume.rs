//! Recover only a pinned, explicitly connected workspace. A project list alone
//! is not a request to enable a receiver. Never adopt an unrelated old device.
use super::*;
use crate::tools::onboarding::{self, Project};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

fn ensure(c: &Connection) -> Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS deck_receiver(
      id INTEGER PRIMARY KEY CHECK(id=1), pending BLOB, disabled INTEGER NOT NULL)",
    )?;
    Ok(())
}

pub(super) fn reset(c: &Connection) -> Result<()> {
    ensure(c)?;
    c.execute("DELETE FROM deck_receiver", [])?;
    Ok(())
}

pub(super) fn forget(c: &Connection) -> Result<()> {
    ensure(c)?;
    c.execute("INSERT OR REPLACE INTO deck_receiver VALUES(1,NULL,1)", [])?;
    Ok(())
}

pub(super) fn managed(c: &Connection, l: &Link) -> Result<bool> {
    Ok(c.table_exists(None, "deck_registration")?
        && c.query_row(
            "SELECT EXISTS(SELECT 1 FROM deck_registration WHERE id=1 AND origin=? AND device=?)",
            [&l.origin, &l.device],
            |r| r.get(0),
        )?)
}

fn pin(c: &Connection) -> Result<Option<(String, String)>> {
    let Some(origin) = hub_scope(c)?.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if !c.table_exists(None, "deck_registration")? {
        return Ok(None);
    }
    ensure(c)?;
    Ok(c.query_row(
        "SELECT origin,device FROM deck_registration WHERE id=1 AND origin=? AND device<>''
        AND NOT EXISTS(SELECT 1 FROM deck_receiver WHERE disabled=1)
        AND NOT EXISTS(SELECT 1 FROM assistant_link)",
        [origin],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()?)
}

#[derive(Serialize, Deserialize)]
struct Pending {
    request: String,
    project: String,
    workspace: String,
    token: String,
}

pub(super) fn restore(dir: &Path, active: &impl Fn() -> bool) -> Result<()> {
    let Some((origin, device)) = pin(&db(dir)?)? else {
        return Ok(());
    };
    let thread = onboarding::thread()?;
    let rows = projects::workspace_catalog(dir, &thread)?;
    let Some(row) = rows.iter().find(|r| {
        r.origin == origin && r.device_id == device && r.business_access && !r.access_pending
    }) else {
        return Ok(());
    };
    if !active() {
        return Ok(());
    }
    bind(dir, row, active, |p, k, fp| {
        // The attempt owns its own stable CLI session, including after a crash.
        Ok(p.resume_receiver(k, k, fp)?)
    })
}

// Keep the encrypted attempt across a restart or an ambiguous HTTP result.
// Never hold SQLite, pause or relocation locks over a network call.
fn bind(
    dir: &Path,
    row: &Project,
    active: &impl Fn() -> bool,
    send: impl FnOnce(&Project, &str, &str) -> Result<String>,
) -> Result<()> {
    let mut c = db(dir)?;
    let matches = |c: &Connection| -> Result<bool> {
        Ok(row.business_access
            && !row.access_pending
            && pin(c)? == Some((row.origin.clone(), row.device_id.clone()))
            && c.query_row(
                "SELECT EXISTS(SELECT 1 FROM deck_registration WHERE id=1 AND workspace=?)",
                [&row.workspace_id],
                |r| r.get::<_, bool>(0),
            )?)
    };
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !matches(&tx)? {
        return Ok(());
    }
    let saved: Option<Vec<u8>> = tx
        .query_row(
            "SELECT pending FROM deck_receiver WHERE pending IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let (sealed, pending) = if let Some(raw) = saved {
        let p: Pending = serde_json::from_slice(&local_data(entropy(), &raw, false)?)?;
        (raw, p)
    } else {
        let p = Pending {
            request: id()?,
            project: row.project_id.clone(),
            workspace: row.workspace_id.clone(),
            token: format!("{:x}", Sha256::digest(random::<32>()?)),
        };
        let raw = local_data(entropy(), &serde_json::to_vec(&p)?, true)?;
        tx.execute("INSERT INTO deck_receiver VALUES(1,?,0)", [&raw])?;
        (raw, p)
    };
    tx.commit()?;
    if pending.workspace != row.workspace_id || !active() {
        return Ok(());
    }
    let mut anchor = row.clone();
    anchor.project_id = pending.project;
    let fp = format!("{:x}", Sha256::digest(&pending.token));
    let root = send(&anchor, &pending.request, &fp)?;
    if !active() {
        return Ok(());
    }
    let l = Link {
        origin: row.origin.clone(),
        device: row.device_id.clone(),
        root,
        token: pending.token,
        doctor: HashMap::new(),
        development: None,
        additional: vec![],
        merge_policy: MergePolicy::default(),
    };
    let raw = local_data(entropy(), &serde_json::to_vec(&l)?, true)?;
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !matches(&tx)?
        || tx.execute(
            "DELETE FROM deck_receiver WHERE pending=? AND disabled=0",
            [sealed],
        )? != 1
    {
        return Ok(());
    }
    tx.execute("INSERT INTO assistant_link VALUES(1,?)", [raw])?;
    tx.commit()?;
    Ok(())
}

#[test]
fn receiver_resume_replays_only_same_registration_and_respects_forget() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let row = Project {
        origin: "https://test.invalid".into(),
        device_id: id()?,
        project_id: id()?,
        workspace_id: id()?,
        business_access: true,
        access_pending: false,
        use_device_flag: true,
        name: None,
    };
    set_deck_hub(dir, &row.origin, Some(&row.device_id))?;
    projects::workspace_rows(dir, vec![row.clone()])?;
    let mut other = row.clone();
    other.device_id = id()?;
    bind(dir, &other, &|| true, |_, _, _| panic!())?;
    let mut prior = None;
    assert!(
        bind(dir, &row, &|| true, |_, key, fp| {
            prior = Some((key.to_owned(), fp.to_owned()));
            Err("lost reply".into())
        })
        .is_err()
    );
    assert!(load(dir)?.is_none());
    bind(dir, &row, &|| true, |_, key, fp| {
        assert_eq!(prior, Some((key.into(), fp.into())));
        Ok(row.project_id.clone())
    })?;
    let l = load(dir)?.unwrap();
    assert_eq!(l.device, row.device_id);
    assert!(l.development.is_none() && l.doctor.is_empty());
    assert!(managed(&db(dir)?, &l)?);
    settings(dir, None, Some(l.device))?;
    bind(dir, &row, &|| true, |_, _, _| panic!())?;
    assert!(load(dir)?.is_none());
    set_deck_hub(dir, &row.origin, Some(&row.device_id))?;
    projects::workspace_rows(dir, vec![row.clone()])?;
    bind(dir, &row, &|| true, |_, _, _| {
        set_deck_hub(dir, "", None)?;
        Ok(row.project_id.clone())
    })?;
    assert!(load(dir)?.is_none());
    Ok(())
}
