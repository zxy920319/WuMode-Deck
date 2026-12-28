use super::*;
use crate::delegation::{Capability, Desktop, Grant};

pub(super) fn target() -> Target {
    Target {
        workspace: [1; 16],
        project: [2; 16],
        device: [3; 16],
        operator: [4; 16],
        ticket: [5; 16],
        execution: [6; 16],
        snapshot: [7; 16],
        revision: 8,
    }
}

fn setup(dir: &Path, t: Target) -> Result<(Ledger, Desktop, Request)> {
    setup_tool(dir, t, Capability::CodexFilterChange)
}
pub(super) fn setup_tool(
    dir: &Path,
    t: Target,
    cap: Capability,
) -> Result<(Ledger, Desktop, Request)> {
    let mut desk = Desktop::open(dir, t)?;
    let issued = std::time::UNIX_EPOCH.elapsed()?.as_secs() as i64;
    let grant = Grant {
        offer: desk.offer(cap)?,
        epoch: 1,
        lease: t.execution,
        issued,
        expires: issued + 90,
    };
    desk.accept(grant)?;
    let req = Request {
        grant,
        request: t.execution,
        approval: [10; 16],
        worktree: [t.workspace[0] + 10; 32],
        baseline: [12; 32],
        input: [13; 32],
    };
    let mut ledger = Ledger::open(dir)?;
    desk.admit(&mut ledger, &req, true, |_| true)?;
    Ok((ledger, desk, req))
}

fn pack(t: Target) -> Value {
    let source = json!({"source":"hub","object_id":uuid(t.ticket),"version":"8","locator":"state"});
    let payload = json!([{"id":"status","kind":"status","required":true,"authority":"verified","text":"private-canary 不可外发","refs":[source]}]);
    json!({"schema":"witchup.context-package/1","purpose":"recovery","mode":"preview","status":"complete",
        "basis":{"compiler_version":"1","policy_version":"1","state":"in_progress","project_id":uuid(t.project),
            "ticket_id":uuid(t.ticket),"snapshot_id":uuid(t.snapshot),"row_version":t.revision},
        "restrictions":["no_egress","requires_fresh_context","preview_only"],
        "sources":[source],"payload":payload,"citations":{"status":[0]},"missing":[],"omitted":[],"conflicts":[],
        "metering":{"units":payload.to_string().chars().count(),"budget_units":BUDGET}})
}

#[test]
fn history_refresh_rechecks_the_latest_audit_entry_and_exact_frame() -> Result<()> {
    let d = tempfile::tempdir()?;
    let t = target();
    let (ledger, mut desk, req) = setup(d.path(), t)?;
    let row = || Entry::read(&ledger, t.execution);
    assert!(row()?.snapshot(&ledger)?.eligible);
    ledger.0.execute(
        "INSERT INTO desktop_audit(scope,epoch,action) VALUES(?,2,'withdrawn')",
        [t.scope()],
    )?;
    assert!(row()?.snapshot(&ledger)?.eligible);
    desk.revoke(req.grant)?;
    assert!(!row()?.snapshot(&ledger)?.eligible);
    let mut frame = ledger.desktop_frame(t.execution)?;
    frame.push(b' ');
    ledger
        .0
        .execute("UPDATE desktop_requests SET frame=?", [frame])?;
    assert!(row().is_err());
    Ok(())
}

#[test]
fn reading_history_without_auto_finish_preserves_the_original_ledger() -> Result<()> {
    let d = tempfile::tempdir()?;
    let (ledger, _desk, _) = setup(d.path(), target())?;
    assert!(!ledger.0.table_exists(None, "auto_finish")?);
    let list = serde_json::to_value(crate::tools::proposal::recent(d.path())?)?;
    assert_eq!(
        list[0]["completion"],
        json!({
            "enabled":false, "generation":0, "attempts":0, "state":"off"
        })
    );
    assert_eq!(list[0]["checks"]["build"], "NotRun");
    assert!(!ledger.0.table_exists(None, "auto_finish")?);
    Ok(())
}

#[test]
fn offline_and_conflict_do_not_replay_or_overwrite() -> Result<()> {
    let d = tempfile::tempdir()?;
    let t = target();
    let (mut l, _desk, req) = setup(d.path(), t)?;
    let k = req.intent()?;
    let b = Baseline {
        workspace: k.workspace,
        branch: [1; 32],
        remote: [2; 32],
        head: [3; 32],
        file: [4; 32],
        contents: [5; 32],
    };
    l.record(&k, Event::Approved, b.fingerprint(), || true)?;
    l.receipt(
        &k,
        Launch {
            pid: 77,
            created: 9,
        },
        [3; 32],
        || true,
    )?;
    l.record(&k, Event::Result, [8; 32], || true)?;
    l.record(&k, Event::Exited, [9; 32], || true)?;
    l.prepare_change(&k, b, b, [8; 32], || true)?;
    l.record(&k, Event::Applied, [8; 32], || true)?;
    let pending = l.pending(&k)?;
    let cursor = t.execution;
    let before = l.0.total_changes();
    for _ in 0..2 {
        let local = read(d.path(), Some(cursor), false)?;
        assert_eq!(local["payload"]["remote"]["status"], "unknown");
        assert_eq!(local["payload"]["local"]["phase"], "applied");
        assert_eq!(
            local["payload"]["local"]["pending"]
                .as_array()
                .unwrap()
                .len(),
            pending.len()
        );
        let view = selected(&l, cursor, true, |_, _| Err("offline"))?;
        assert_eq!(view["payload"]["remote"]["status"], "offline");
        let view = selected(&l, cursor, true, |_, _| {
            Ok(pack(Target { revision: 9, ..t }).to_string().into_bytes())
        })?;
        assert_eq!(view["payload"]["remote"]["status"], "changed");
        assert_eq!(view["payload"]["local"]["revision"], 8);
        assert!(view["payload"]["local"]["last_at"].as_i64().unwrap() > 0);
        assert!(!view.to_string().contains("private-canary"));
    }
    assert_eq!(l.0.total_changes(), before);
    assert_eq!(pending, l.pending(&k)?);
    let concurrent = selected(&l, cursor, true, |_, _| {
        l.acknowledge(&k, pending[0].0).unwrap();
        Ok(pack(t).to_string().into_bytes())
    })?;
    assert_eq!(concurrent["payload"]["remote"]["status"], "recheck");
    assert_eq!(l.pending(&k)?, pending[1..]);
    Ok(())
}

#[test]
fn withdrawal_and_same_tree_new_turn_never_reuse_old_evidence() -> Result<()> {
    let d = tempfile::tempdir()?;
    let t = target();
    let (l, mut desk, r) = setup(d.path(), t)?;
    desk.revoke(r.grant)?;
    let observe = || selected(&l, t.execution, true, |_, _| panic!("no client call"));
    assert_eq!(observe()?["payload"]["local"]["state"], "historical");
    assert_eq!(l.pending(&r.intent()?)?.len(), 1);
    l.0.execute("UPDATE turns SET phase='cancelled'", [])?;
    let (_l, _d, _r) = setup(
        d.path(),
        Target {
            execution: [21; 16],
            ..t
        },
    )?;
    assert_eq!(observe()?["payload"]["local"]["state"], "superseded");
    l.0.execute("UPDATE turns SET device=randomblob(16)", [])?;
    assert!(observe().is_err());
    Ok(())
}

#[test]
fn reject_bad_sources_routes_meter_and_overflow() -> Result<()> {
    let t = target();
    let good = pack(t);
    assert_eq!(
        projection(&serde_json::to_vec(&good)?, t).unwrap()["status"],
        "complete"
    );
    for path in [
        "/schema",
        "/basis/project_id",
        "/basis/ticket_id",
        "/metering/units",
        "/citations/status/0",
        "/sources/0/source",
        "/sources/0/locator",
    ] {
        let mut bad = good.clone();
        *bad.pointer_mut(path).unwrap() = json!("file:///private-canary");
        assert!(projection(&serde_json::to_vec(&bad)?, t).is_none());
    }
    assert!(projection(&vec![0; (2 << 20) + 1], t).is_none());
    let v = json!({"local":{"events":["x".repeat(800)],"pending":[3]}});
    let trimmed = bounded(v.clone(), 100)?;
    assert!(trimmed["payload"]["local"]["events"].is_null());
    assert_eq!(trimmed["payload"]["local"]["pending"], json!([3]));
    assert_eq!(
        trimmed["metering"]["units"],
        trimmed["payload"].to_string().chars().count()
    );
    assert!(bounded(v, 5).is_err());
    Ok(())
}

#[test]
fn service_requires_live_epoch_and_explicit_cursor_for_remote() {
    let mut service = crate::service::Service::default();
    let epoch = service.call(br#"{"action":"start"}"#, false).epoch;
    let mut q = json!({"action":"task_context","epoch":epoch});
    assert_eq!(
        service.context_query(&serde_json::to_vec(&q).unwrap()),
        Some((None, false))
    );
    q["remote"] = json!(true);
    assert!(
        service
            .context_query(&serde_json::to_vec(&q).unwrap())
            .is_none()
    );
    q["cursor"] = json!([7u8; 16].to_vec());
    assert!(
        service
            .context_query(&serde_json::to_vec(&q).unwrap())
            .is_some()
    );
    q["epoch"] = json!(epoch + 1);
    assert!(
        service
            .context_query(&serde_json::to_vec(&q).unwrap())
            .is_none()
    );
}

#[test]
#[ignore = "run validation/context_preview.py with matching CLI sources"]
fn cli_preview_contract() -> Result<()> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::io::stdin()
        .take((2 << 20) + 1)
        .read_to_end(&mut bytes)?;
    let v = projection(&bytes, target()).ok_or("projection rejected")?;
    assert_eq!(v["status"], "complete");
    assert!(!v.to_string().contains("private-canary"));
    Ok(())
}

#[test]
fn mixed_restart_is_read_only_and_late_receipts_remove_actions() -> Result<()> {
    use crate::tools::proposal::{completion, recent};
    let d = tempfile::tempdir()?;
    let dir = d.path();
    let mut owners = Vec::new();
    let mut saved = None;
    for n in 1u8..=8 {
        let t = Target {
            workspace: [if n == 8 { 1 } else { n }; 16],
            execution: [n + 50; 16],
            ..target()
        };
        let (mut l, desk, r) = setup_tool(dir, t, Capability::CodexNativeCheck)?;
        owners.push(desk);
        let k = r.intent()?;
        if n == 8 {
            continue;
        }
        l.record(&k, Event::Approved, [7; 32], || true)?;
        l.receipt(
            &k,
            Launch {
                pid: 77,
                created: 9,
            },
            [3; 32],
            || true,
        )?;
        match n {
            1 | 2 => l.record(&k, Event::Cancelled, [4; 32], || true)?,
            3 => l.record(&k, Event::Unknown, [5; 32], || true)?,
            _ => {
                l.save_answer(&k, Some([6; 32]), 42, || true)?;
                if n == 7 {
                    saved = Some(r);
                    continue;
                }
                for (seq, _) in l.pending(&k)? {
                    l.acknowledge(&k, seq)?
                }
                completion::select(dir, t.execution, 0, true, |_| true)?;
                let state = match n {
                    4 => "done",
                    5 => "waiting",
                    _ => "verify",
                };
                l.0.execute(
                    "UPDATE auto_finish SET attempts=1,state=? WHERE execution=?",
                    params![state, t.execution],
                )?;
            }
        }
    }
    let rows = || -> Result<Value> { Ok(serde_json::to_value(recent(dir)?)?) };
    let first = rows()?;
    for row in first.as_array().unwrap() {
        let id = serde_json::from_value(row["cursor"].clone())?;
        let detail = read(dir, Some(id), false)?;
        let local = &detail["payload"]["local"];
        for field in [
            "review", "events", "request", "ticket", "project", "checkout",
        ] {
            assert_eq!(row[field], local[field], "{field}");
        }
        assert_eq!(row["pending"], local["pending"].as_array().unwrap().len());
    }
    let actual = first
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["review"]["category"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        actual,
        [
            "approval",
            "pending",
            "unknown",
            "recovered",
            "done",
            "unknown",
            "interrupted",
            "newer"
        ]
    );
    let l = reader(dir)?;
    let count = || {
        l.0.query_row("SELECT count(*) FROM turn_events", [], |row| {
            row.get::<_, usize>(0)
        })
    };
    let before = count()?;
    assert_eq!(rows()?, first);
    assert_eq!(count()?, before);
    let r = saved.unwrap();
    let k = r.intent()?;
    let writer = Ledger::open(dir)?;
    for (seq, _) in writer.pending(&k)? {
        writer.acknowledge(&k, seq)?
    }
    assert_eq!(rows()?[1]["review"]["category"], "ready");
    owners[6].revoke(r.grant)?;
    assert_eq!(rows()?[1]["review"]["category"], "historical");
    assert_eq!(count()?, before);
    Ok(())
}
