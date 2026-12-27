//! CC-10. Native host only. An existing, authenticated app-server transport
//! and an explicit user gesture are required. No process or turn launcher.
use super::*;
use crate::{
    delegation::{Capability, nonce},
    tools::{ALL, Tool, package::Package},
};
use sha2::{Digest, Sha256};

const VERSION: &str = "0.175.0";
pub(super) fn profiles(device: [u8; 16]) -> Value {
    let device = uuid(Sha256::digest(device)[..16].try_into().unwrap());
    json!(ALL.map(|tool| {
        let version = tool.profile().map(|(v, _)| v);
        let verified = tool == Tool::Codex && version == Some(VERSION);
        json!({"device_ref":device,"tool":tool.name(),"reviewed_version":version,
            "result":if verified{"connected_only"}else{"manual"},
            "verified_at":if verified{Some("2026-12-27")}else{None},
            "operations":if verified{&["locate","resume","ticket_attachment"][..]}else{&[]},
            "requires":"pinned_live_owner","fallback":"manual"})
    }))
}

pub(super) fn receipt(db: &Ledger, id: [u8; 16]) -> Result<Value> {
    if !db.0.table_exists(None, "handoff_once")? {
        return Ok(Value::Null);
    }
    Ok(db.0.query_row("SELECT event, status, expires, expires>unixepoch()*1000 FROM handoff_once WHERE execution=?",[id],|r|{
        let key:[u8;16]=r.get(0)?;
        let state:String=r.get(1)?;
        let status=match state.as_str(){"received"=>"received","target"=>"target","requested" if r.get::<_,bool>(3)?=>"requested",_=>"unknown"};
        Ok(json!({"event_id":uuid(key),"type":"handoff","target_ref":uuid(id),"expires_at":r.get::<_,i64>(2)?,"status":status}))
    }).optional()?.unwrap_or(Value::Null))
}

/// The host owns the authenticated connection. It supplies all matching
/// candidates, never a renderer-provided native ID or a window title.
pub struct Selection<'a> {
    pub request: Request,
    pub candidates: &'a [&'a str],
    pub version: &'a str,
    pub package: &'a Package,
}
fn bound(dir: &Path, r: Request, id: &str) -> Result<()> {
    let k = r.intent()?;
    let db = reader(dir)?;
    let row = observe(&db, k.execution)?;
    if row.local["review"]["category"] != "ready" {
        return Err("review required".into());
    }
    if row.request != r
        || row.local["state"] != "observed"
        || row.local["phase"] != "proposed"
        || !row.local["delivery"].is_null()
        || row.local["checkout"] == "reserved"
    {
        return Err("unavailable".into());
    }
    let table = match r.grant.offer.capability {
        Capability::CodexNativeCheck if db.answer(&k)?.is_some_and(|v| v.0) => "local_answers",
        Capability::CodexText => {
            db.full_text(&k)?;
            "final_text"
        }
        _ => return Err("unsupported".into()),
    };
    let expected: [u8; 32] = db.0.query_row(
        &format!("SELECT session_tag FROM {table} WHERE execution=?"),
        [k.execution],
        |row| row.get(0),
    )?;
    let tag: [u8; 32] = Sha256::new()
        .chain_update(k.execution)
        .chain_update(k.device)
        .chain_update(k.workspace)
        .chain_update(k.digest)
        .chain_update(id.as_bytes())
        .finalize()
        .into();
    if expected != tag {
        return Err("mismatch".into());
    }
    Ok(())
}
/// Only for the original connected recipient. The caller must enforce a
/// bounded RPC timeout and recheck user consent and transport ownership on
/// every live() call. A timeout is terminal. Do not retry with a new target.
pub fn transfer(
    dir: &Path,
    s: Selection<'_>,
    live: impl Fn() -> bool,
    rpc: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Value> {
    checked(
        dir,
        s.request,
        s.candidates,
        s.version,
        || live() && s.package.tool() == Tool::Codex && s.package.recheck().is_ok(),
        rpc,
    )
}
fn checked(
    dir: &Path,
    r: Request,
    candidates: &[&str],
    version: &str,
    live: impl Fn() -> bool,
    mut rpc: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Value> {
    let [id] = candidates else {
        return Err("manual".into());
    };
    let t = r.grant.offer.target;
    let guard = || -> Result<()> {
        if !live()
            || version != VERSION
            || Tool::Codex.profile().map(|p| p.0) != Some(VERSION)
            || id.len() != 36
            || !id.bytes().enumerate().all(|(i, b)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            })
        {
            return Err("manual".into());
        }
        bound(dir, r, id)
    };
    guard()?;
    let db = crate::store::control(dir)?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS handoff_once(execution BLOB PRIMARY KEY NOT NULL,event BLOB NOT NULL,status TEXT NOT NULL,expires INTEGER NOT NULL);")?;
    let read = || receipt(&reader(dir)?, t.execution);
    if !read()?.is_null() {
        return read();
    }
    let idle = |v: &Value| v["thread"]["id"] == *id && v["thread"]["status"]["type"] == "idle";
    if !idle(
        &rpc("thread/read", json!({"threadId":id,"includeTurns":false}))
            .map_err(|_| "unavailable")?,
    ) {
        return Err("manual".into());
    }
    guard()?;
    let event = nonce()?;
    if db.execute(
        "INSERT OR IGNORE INTO handoff_once VALUES(?,?,'requested',unixepoch()*1000+6000)",
        params![t.execution, event],
    )? != 1
    {
        return read();
    }
    let mut run = || -> Result<()> {
        guard()?;
        if !idle(&rpc(
            "thread/resume",
            json!({"threadId":id,"excludeTurns":true}),
        )?) {
            return Err("unknown".into());
        }
        guard()?;
        db.execute(
            "UPDATE handoff_once SET status='target' WHERE event=?",
            [event],
        )?;
        let key = uuid(event);
        let pointer = json!({"project_id":uuid(t.project),"ticket_id":uuid(t.ticket)});
        let same = |a: &Value| {
            a["identityKey"] == key
                && a["attachmentType"] == "wumode.ticket"
                && a["payload"] == pointer
        };
        guard()?;
        db.execute(
            "UPDATE handoff_once SET status='unknown' WHERE event=?",
            [event],
        )?;
        let result = rpc(
            "thread/attachment/add",
            json!({"threadId":id,"attachmentType":"wumode.ticket","identityKey":key,"payload":pointer}),
        )?;
        let ack = &result["attachment"];
        if !same(ack) || !ack["id"].is_string() || result["outcome"] != "created" {
            return Err("unknown".into());
        }
        guard()?;
        let rows = rpc("thread/attachment/list", json!({"threadId":id,"limit":32}))?;
        if rows["data"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|a| same(a) && a["id"] == ack["id"]))
        {
            guard()?;
            db.execute(
                "UPDATE handoff_once SET status='received' WHERE event=?",
                [event],
            )?;
        }
        Ok(())
    };
    if run().is_err() {
        db.execute(
            "UPDATE handoff_once SET status='unknown' WHERE event=? AND status='requested'",
            [event],
        )?;
    }
    guard()?;
    read()
}
#[cfg(test)]
mod tests;
