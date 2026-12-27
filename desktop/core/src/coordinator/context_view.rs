//! Read-only recovery projection. No session directory, checkout, process,
//! acknowledgement or persisted context is opened by a lookup.
use super::*;
use crate::{
    delegation::{Request, Target},
    tools::{onboarding, proposal::uuid},
};
use rusqlite::OpenFlags;
use serde_json::{Value, json};

const BUDGET: usize = 32_000;
pub mod handoff;
mod review;
pub(crate) use review::summary;

fn reader(dir: &Path) -> Result<Ledger> {
    Ok(Ledger(Connection::open_with_flags(
        crate::names::db_path(dir),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?))
}

struct Observation {
    request: Request,
    local: Value,
    at: i64,
    eligible: bool,
}

pub(crate) fn delivery(db: &Ledger, id: [u8; 16]) -> Result<Value> {
    if !db.0.table_exists(None, "checkout_removal")? {
        return Ok(Value::Null);
    }
    let phase:Option<String>=db.0.query_row(
        "SELECT r.phase FROM checkout_removal r JOIN checkout_assignments a USING(execution,root)
        WHERE execution=? AND a.released IS NOT NULL AND r.phase IN ('deleting','removed')",
        [id],|r|r.get(0)).optional()?;
    let Some(phase) = phase else {
        return Ok(Value::Null);
    };
    let mut out = json!({"phase":phase,"path_usable":false});
    if db.0.table_exists(None, "checkout_delivery")? {
        let refs:Option<(String,String)>=db.0.query_row(
            "SELECT d.head,d.merged FROM checkout_delivery d JOIN checkout_removal r USING(execution,root)
            WHERE execution=?",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
        if let Some((head, merged)) = refs
            && [&head, &merged]
                .iter()
                .all(|sha| sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            out["head"] = json!(head);
            out["merged"] = json!(merged);
        }
    }
    Ok(out)
}

fn observe(db: &Ledger, id: [u8; 16]) -> Result<Observation> {
    let _tx = db.history_snapshot()?;
    snapshot(db, id)
}
fn snapshot(db: &Ledger, id: [u8; 16]) -> Result<Observation> {
    let frame = db.desktop_frame(id)?;
    let req = Request::parse(&frame)?;
    let k = req.intent()?;
    let target = req.grant.offer.target;
    if id != k.execution || !target.valid() || serde_json::to_vec(&req)? != frame {
        return Err("unbound request".into());
    }
    let phase = db.existing(&k)?.ok_or("turn missing")?;
    let events = db.timeline(id)?;
    let pending = db.pending(&k)?;
    let last = events.last().ok_or("missing events")?;
    let at: i64 = db.0.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
    let current=db.0.query_row(
        "SELECT EXISTS(SELECT 1 FROM desktop_epochs e JOIN desktop_audit a USING(scope,epoch)
        WHERE e.scope=?1 AND e.epoch=?2 AND e.lease=?3 AND a.action='accepted'
        AND NOT EXISTS(SELECT 1 FROM desktop_audit b WHERE b.scope=e.scope AND b.epoch=e.epoch AND b.seq>a.seq))",
        params![target.scope(),k.lease,req.grant.lease],|r|r.get::<_,bool>(0))?;
    let superseded=db.0.query_row(
        "SELECT EXISTS(SELECT 1 FROM turns t JOIN turn_events e USING(execution)
        WHERE t.workspace=? AND e.kind='intent' AND e.seq>(SELECT seq FROM turn_events WHERE execution=? AND kind='intent'))",
        params![k.workspace,id],|r|r.get::<_,bool>(0))?;
    let checkout = db.checkout_state(id)?;
    if checkout.is_some() && !db.0.query_row(
        "SELECT EXISTS(SELECT 1 FROM checkout_assignments a JOIN cache_leases l USING(execution)
        JOIN turn_events e USING(execution) WHERE a.execution=? AND a.binding=? AND l.lease=? AND a.root=l.root
        AND l.ended IS a.released AND a.proof=e.proof AND e.kind='apply_intent' AND e.ack=1)",
        params![id,req.baseline,k.lease],|r|r.get::<_,bool>(0))? {
        return Err("checkout changed".into())
    }
    let checks = db.checks(&k).ok();
    let state = if superseded {
        "superseded"
    } else if matches!(phase.as_str(), "cancelled" | "unknown") || checks.is_none() {
        "uncertain"
    } else if !current
        || k.expires <= at
        || req.grant.issued > at
        || last.1 > at
        || at - last.1 > 120
    {
        "historical"
    } else if !pending.is_empty() {
        "pending"
    } else {
        "observed"
    };
    let eligible = matches!(state, "observed" | "pending");
    let phase = if checks.is_some() || matches!(phase.as_str(), "cancelled" | "unknown") {
        phase.as_str()
    } else {
        "unknown"
    };
    let delivery = delivery(db, id)?;
    let mut local = json!({
        "manual_pointer": current && !superseded && k.expires>at && req.grant.issued<=at
            && last.1<=at && at-last.1<=120 && (eligible || matches!(last.0.as_str(),"stopped"|"uncertain")),
        "adapters":handoff::profiles(target.device),
        "handoff":handoff::receipt(db,id)?,
        "delivery":delivery,"pointer":{"project_id":uuid(target.project),"ticket_id":uuid(target.ticket)},
        "source":"desktop","project":uuid(target.project),"ticket":uuid(target.ticket),
        "execution":uuid(id),"request":uuid(k.request),"snapshot":uuid(k.snapshot),"epoch":k.lease,
        "revision":target.revision,"phase":phase,"state":state,"checkout":checkout,"checks":checks,
        "last_event":last.0,"last_at":last.1,"pending":pending.iter().map(|(seq,_)|seq).collect::<Vec<_>>(),
        "result_recorded":events.iter().any(|e|e.0=="result"),"events":events
    });
    local["review"] = review::classify(db, &req, &local)?;
    Ok(Observation {
        request: req,
        local,
        at,
        eligible,
    })
}

fn valid_ref(r: &Value) -> bool {
    matches!(r["source"].as_str(), Some("hub" | "idea"))
        && ["object_id", "version", "locator"].iter().all(|key| {
            r[key].as_str().is_some_and(|s| {
                !s.trim().is_empty()
                    && s.len() <= 512
                    && !s.chars().any(char::is_control)
                    && !s.contains(['\\', ':'])
                    && !s.starts_with('/')
                    && !s.contains("..")
            })
        })
}

// Keep only the attributed status and counts. Text, paths, commands, provider
// prompts and even the original source locators never cross the IPC boundary.
fn projection(bytes: &[u8], t: Target) -> Option<Value> {
    if bytes.len() > 2 << 20 {
        return None;
    }
    crate::unique::check(bytes).ok()?;
    #[derive(serde::Deserialize)]
    struct Payload<'a> {
        #[serde(borrow)]
        payload: &'a serde_json::value::RawValue,
    }
    let raw: Payload = serde_json::from_slice(bytes).ok()?;
    let v: Value = serde_json::from_slice(bytes).ok()?;
    let b = &v["basis"];
    let guards = v["restrictions"].as_array()?;
    let status = v["status"].as_str()?;
    let units = raw.payload.get().chars().count();
    if v["schema"] != "witchup.context-package/1"
        || v["mode"] != "preview"
        || v["purpose"] != "recovery"
        || !matches!(status, "partial" | "complete")
        || b["compiler_version"] != "1"
        || b["project_id"] != uuid(t.project)
        || b["ticket_id"] != uuid(t.ticket)
        || !["no_egress", "requires_fresh_context", "preview_only"]
            .iter()
            .all(|s| guards.iter().any(|g| g == s))
        || v["metering"]["units"] != units
        || units > BUDGET
        || v["metering"]["budget_units"] != BUDGET
    {
        return None;
    }
    let state = b["state"].as_str()?;
    if !matches!(
        state,
        "todo" | "backlog" | "in_progress" | "blocked" | "done" | "cancelled"
    ) {
        return None;
    }
    let sources = v["sources"].as_array()?;
    let blocks = v["payload"].as_array()?;
    let citations = v["citations"].as_object()?;
    if sources.is_empty()
        || !sources.iter().all(valid_ref)
        || !sources
            .iter()
            .any(|s| s["source"] == "hub" && s["object_id"] == uuid(t.ticket))
        || !blocks.iter().any(|b| b["required"] == true)
        || blocks.len() != citations.len()
    {
        return None;
    }
    let mut seen = std::collections::BTreeSet::new();
    for block in blocks {
        let id = block["id"].as_str()?;
        let refs = block["refs"].as_array()?;
        let indices = citations.get(id)?.as_array()?;
        if !seen.insert(id)
            || id.is_empty()
            || !block["text"].is_string()
            || !block["required"].is_boolean()
            || refs.is_empty()
            || refs.len() != indices.len()
            || !refs
                .iter()
                .zip(indices)
                .all(|(r, i)| i.as_u64().and_then(|i| sources.get(i as usize)) == Some(r))
        {
            return None;
        }
    }
    let missing = v["missing"].as_array()?.len();
    let conflicts = v["conflicts"].as_array()?.len();
    let revision = b["row_version"].as_i64().filter(|n| *n > 0)?;
    let matches = b["snapshot_id"] == uuid(t.snapshot) && revision == t.revision;
    Some(
        json!({"source":"hub","status":if matches{status}else{"changed"},"state":state,"revision":revision,
        "missing":missing,"conflicts":conflicts,"omitted":v["omitted"].as_array()?.len(),"sources":sources.len()}),
    )
}

fn bounded(mut view: Value, budget: usize) -> Result<Value> {
    for _ in 0..2 {
        let units = serde_json::to_string(&view)?.chars().count();
        if units <= budget {
            return Ok(
                json!({"payload":view,"metering":{"units":units,"budget_units":budget},"preview_only":true,"no_egress":true}),
            );
        }
        view["local"]
            .as_object_mut()
            .ok_or("invalid payload")?
            .remove("events");
        view["omitted"] = json!(["events"]);
    }
    Err("budget_required".into())
}

fn selected(
    db: &Ledger,
    id: [u8; 16],
    remote: bool,
    fetch: impl FnOnce(Target, usize) -> onboarding::Result<Vec<u8>>,
) -> Result<Value> {
    let before = observe(db, id)?;
    let mut hub = json!({"status":"unknown"});
    let mut row = before;
    if remote && row.eligible {
        let target = row.request.grant.offer.target;
        let result = fetch(target, BUDGET);
        let after = observe(db, id)?;
        hub = if row.request != after.request || row.local != after.local || !after.eligible {
            json!({"status":"recheck"})
        } else {
            match result {
                Ok(bytes) => {
                    projection(&bytes, target).unwrap_or_else(|| json!({"status":"invalid"}))
                }
                Err(code) => json!({"status":code}),
            }
        };
        row = after;
    }
    bounded(
        json!({"local":row.local,"remote":hub,"checked_at":row.at}),
        BUDGET,
    )
}

pub fn read(dir: &Path, cursor: Option<[u8; 16]>, remote: bool) -> Result<Value> {
    let db = reader(dir)?;
    if let Some(id) = cursor {
        return selected(&db, id, remote, onboarding::context_preview);
    }
    if remote {
        return Err("selection required".into());
    }
    let _tx = db.history_snapshot()?;
    let rows = db
        .recent_desktop()?
        .into_iter()
        .map(|(cursor, started)| json!({"cursor":cursor,"started":started}))
        .collect::<Vec<_>>();
    Ok(json!({"recent":rows}))
}
#[cfg(test)]
mod tests;
