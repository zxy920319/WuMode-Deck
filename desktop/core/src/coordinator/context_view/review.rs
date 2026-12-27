//! Local restart review. No transport, result bodies, process enumeration,
//! acknowledgements, new approvals or worker creation on this path.
use super::*;

pub(crate) fn summary(db: &Ledger, id: [u8; 16]) -> Value {
    // recent() already holds its read transaction. A damaged history entry
    // must not turn into a plausible action on a different row.
    snapshot(db, id)
        .map(|row| row.local["review"].clone())
        .unwrap_or_else(|_| json!({"category":"unknown"}))
}

pub(super) fn classify(db: &Ledger, r: &Request, local: &Value) -> Result<Value> {
    let k = r.intent()?;
    let id = k.execution;
    let (choice, attempts, submission) = if db.0.table_exists(None, "auto_finish")? {
        db.0.query_row("SELECT state,attempts,submission IS NOT NULL,digest FROM auto_finish WHERE execution=?",
            [id],|row|Ok((row.get::<_,String>(0)?,row.get::<_,i64>(1)?,row.get::<_,bool>(2)?,row.get::<_,[u8;32]>(3)?)))
            .optional()?.map(|(state,n,prior,digest)|if digest==k.digest{(state,n,prior)}else{("unknown".to_string(),0,true)}).unwrap_or_default()
    } else {
        Default::default()
    };
    let phase = local["phase"].as_str().unwrap_or("unknown");
    let category = if local["state"] == "superseded" {
        "newer"
    } else if phase == "cancelled" && local["last_event"] == "stopped" {
        "interrupted"
    } else if phase == "unknown" {
        "unknown"
    } else if choice == "done" || phase == "complete" {
        "done"
    } else if submission || matches!(choice.as_str(), "verify" | "limit" | "stopped" | "paused") {
        "unknown"
    } else if local["state"] == "historical" {
        "historical"
    } else if phase == "started" {
        let (pid, birth): (u32, u64) = db.0.query_row(
            "SELECT pid,birth FROM turns WHERE execution=?",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        if crate::processes::same_live_process(pid, birth) {
            "running"
        } else {
            "unknown"
        }
    } else if phase == "intent" {
        "approval"
    } else if matches!(phase, "approved" | "result" | "applying") {
        "unknown"
    } else if local["state"] == "pending" || local["checkout"] == "reserved" {
        "pending"
    } else if choice == "recovering" {
        "checking"
    } else if attempts > 0 && choice == "waiting" {
        "recovered"
    } else if phase == "proposed" && local["delivery"].is_null() && match r.grant.offer.capability {
        crate::delegation::Capability::CodexNativeCheck => {
            db.answer(&k)?.is_some_and(|answer| answer.0)
        }
        crate::delegation::Capability::CodexText => db.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM final_text WHERE execution=? AND length(session_tag)=32)",
            [id],
            |row| row.get::<_, bool>(0),
        )?,
        _ => false,
    } {
        "ready"
    } else {
        "recorded"
    };
    Ok(
        json!({"category":category,"epoch":k.lease,"last_at":local["last_at"],
        "receipt":local["handoff"]["status"]}),
    )
}
