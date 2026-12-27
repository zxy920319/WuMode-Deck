//! A handoff is a local preview. Only Hub's Owner UI can issue a command.
use super::*;

pub(super) fn candidate(row: &Value, now: u64) -> Option<Decision> {
    if row["localPhase"] != "running"
        || row["state"] != "running"
        || row["pendingReceipt"] != false
        || row["meterState"] == "shared"
        || row["tickets"].as_array()?.len() != 1
        || ["request", "execution", "projectId"]
            .iter()
            .any(|k| text(row, k).is_empty())
        || row["turn"].as_u64().is_none()
        || row["expiry"].as_u64().is_some_and(|t| t <= now)
    {
        return None;
    }
    let s = &row["usage"]["pulse"]["signals"][0];
    let at = s["at"].as_u64()? / 1000;
    if at > now || now - at >= 900 || s["events"].as_array()?.len() < 2 {
        return None;
    }
    let (rank, reason) = match text(s, "kind") {
        "failure" => (0, "同错未恢复，请核对阻塞"),
        "full" => (1, "修改后反复全测，请核对验证范围"),
        _ => return None,
    };
    Some(Decision {
        rank,
        reason,
        route: "task",
        group: None,
        revision: json!([
            row["projectId"],
            row["tickets"],
            row["request"],
            row["execution"],
            row["turn"],
            row["usage"]["meter"],
            s
        ]),
        expiry: (now + 300)
            .min(at + 900)
            .min(row["expiry"].as_u64().unwrap_or(u64::MAX)),
    })
}
pub(super) fn preview(reason: &str) -> Option<&'static str> {
    match reason {
        "同错未恢复，请核对阻塞" => {
            Some("请先汇报当前阻塞、已试方法和结果，说明下一步需要我决定什么。")
        }
        "修改后反复全测，请核对验证范围" => Some(
            "请核对项目要求和当前验证阶段。若允许局部验证，先跑受影响的测试，保留规定的完整回归。",
        ),
        _ => None,
    }
}
pub(super) fn hide_expected(c: &rusqlite::Connection, rows: &mut Vec<Value>) -> crate::Result<()> {
    let mut stmt = c.prepare(
        "SELECT EXISTS(SELECT 1 FROM workspace_handoffs WHERE token=? AND action='expected')",
    )?;
    for r in rows.iter_mut().filter(|r| r["preview"].is_string()) {
        if stmt.query_row([text(r, "token")], |r| r.get::<_, bool>(0))? {
            *r = Value::Null
        }
    }
    rows.retain(|r| !r.is_null());
    Ok(())
}
fn select<'a>(data: &'a Value, q: &Value, now: u64) -> Option<(&'a Value, &'a Value)> {
    let d = data["decisions"].as_array()?.iter().find(|r| {
        r["token"] == q["token"]
            && r["preview"].is_string()
            && r["expiry"].as_u64().is_some_and(|end| end > now)
    })?;
    let [t] = d["targets"].as_array()?.as_slice() else {
        return None;
    };
    if q["confirm"] != true || t["id"] != q["target"] {
        return None;
    }
    let mut rows = data["items"]
        .as_array()?
        .iter()
        .filter(|r| r["request"] == t["request"]);
    let r = rows.next()?;
    if rows.next().is_some() || candidate(r, now).is_none() {
        return None;
    }
    Some((d, r))
}
pub(super) fn record(
    c: &rusqlite::Connection,
    token: &str,
    action: &str,
    now: u64,
) -> crate::Result<()> {
    c.execute("INSERT INTO workspace_handoffs VALUES(?1,?2,?3) ON CONFLICT(token,action) DO UPDATE SET updated=excluded.updated",rusqlite::params![token,action,now])?;
    Ok(())
}
pub fn execute(dir: &Path, q: &Value) -> crate::Result<Value> {
    let mode = match text(q, "mode") {
        s @ ("copy" | "expected" | "board") => s,
        _ => return Err("mode".into()),
    };
    let hub = match text(q, "source") {
        "sessions" => false,
        "hub" => true,
        _ => return Err("source".into()),
    };
    let clock = || {
        std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_secs()
    };
    let mut data = super::super::sessions::query(dir, hub)?;
    attach(dir, text(q, "source"), &mut data, clock())?;
    let (_, r) = select(&data, q, clock()).ok_or("stale")?;
    let link = if mode == "board" {
        Some(
            super::super::sessions::board(
                dir,
                text(&data, "scope"),
                text(r, "projectId"),
                r["tickets"][0].as_str().ok_or("ticket")?,
            )
            .ok_or("board")?,
        )
    } else {
        None
    };
    // Verify assignment, snapshot and execution with the sealed Client.
    crate::tools::mobile::expectations::execute(
        dir,
        &json!({"action":"expectations","request":r["request"],"execution":r["execution"],"turn":r["turn"]}),
    )?;
    let mut fresh = super::super::sessions::query(dir, false)?;
    attach(dir, "sessions", &mut fresh, clock())?;
    let (d, _) = select(&fresh, q, clock()).ok_or("changed")?;
    record(&db(dir)?, text(d, "token"), mode, clock())?;
    Ok(json!({"preview":d["preview"],"board":link,"expected":mode=="expected","sent":false}))
}

#[test]
fn refresh_feedback_and_new_incident() -> crate::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut row = json!({"ref":"local/r","request":"r","project":"p","projectId":"p","tickets":["t"],"execution":"e","turn":1,"localPhase":"running","state":"running","pendingReceipt":false,"usage":{"meter":"m","pulse":{"signals":[{"at":100000,"kind":"failure","events":[{"id":"a"},{"id":"b"}]}]}}});
    let view = |row: &Value, source: &str, now| -> crate::Result<Value> {
        let mut data = json!({"scope":"s","items":[row]});
        attach(dir.path(), source, &mut data, now)?;
        Ok(data)
    };
    let d = view(&row, "hub", 110)?;
    let first = &d["decisions"][0];
    assert!(text(first, "preview").contains("阻塞"));
    let token = text(first, "token");
    let mut q = json!({"token":token,"target":first["targets"][0]["id"],"confirm":false});
    assert!(select(&d, &q, 110).is_none());
    q["confirm"] = json!(true);
    assert!(select(&d, &q, 110).is_some());
    assert!(select(&d, &q, 411).is_none());
    update(dir.path(), token, "decision_later", 111)?;
    update(dir.path(), token, "decision_seen", 112)?;
    let reload = view(&row, "sessions", 115)?;
    assert_eq!(reload["decisions"][0]["token"], token);
    assert_eq!(reload["decisions"][0]["seen"], true);
    assert_eq!(reload["decisions"][0]["later"], 3711);
    record(&db(dir.path())?, token, "expected", 120)?;
    update(dir.path(), token, "decision_restore", 121)?;
    assert_eq!(view(&row, "hub", 122)?["decisions"], json!([]));
    row["usage"]["pulse"]["signals"][0]["events"][1]["id"] = json!("c");
    let new = view(&row, "hub", 123)?;
    assert_ne!(new["decisions"][0]["token"], token);
    assert!(select(&new, &q, 123).is_none());
    row["usage"]["pulse"]["signals"][0]["kind"] = json!("full");
    let full = view(&row, "sessions", 123)?;
    assert!(text(&full["decisions"][0], "preview").contains("完整回归"));
    assert_eq!(view(&row, "hub", 1000)?["decisions"], json!([]));
    for (field, v) in [
        ("localPhase", json!("paused")),
        ("pendingReceipt", json!(true)),
        ("meterState", json!("shared")),
        ("tickets", json!([])),
        ("state", json!("offline")),
    ] {
        let mut other = row.clone();
        other[field] = v;
        assert_eq!(view(&other, "hub", 123)?["decisions"], json!([]));
    }
    row["usage"]["pulse"]["signals"] = json!([]);
    assert_eq!(view(&row, "hub", 125)?["decisions"], json!([]));
    assert!(
        execute(
            dir.path(),
            &json!({"source":"sessions","mode":"board","confirm":true,"token":token})
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn live_failure_to_handoff_and_recovery() -> crate::Result<()> {
    use std::io::Write;
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("test.jsonl");
    let mut f = std::fs::File::create(&path)?;
    writeln!(
        f,
        "{}",
        json!({"type":"session_meta","payload":{"id":"fixture"}})
    )?;
    let mut append = |i| {
        let at = format!("2026-01-02T00:00:0{i}Z");
        let event = |payload: Value| json!({"type":"event_msg","payload":payload,"timestamp":at});
        writeln!(
            f,
            "{}",
            json!({"type":"turn_context","payload":{"model":"demo","turn_id":format!("turn-{i}")}})
        )
        .unwrap();
        writeln!(f,"{}",event(json!({"type":"exec_command_end","command":["cargo","build"],"cwd":"isolated","call_id":format!("x-{i}"),"exit_code":if i==3{0}else{1},"error_code":"failed"}))).unwrap();
        writeln!(f,"{}",event(json!({"type":"token_count","info":{"response_id":format!("reply-{i}"),"last_token_usage":{"input_tokens":10,"output_tokens":5,"reasoning_output_tokens":0,"cached_input_tokens":3}}}))).unwrap();
    };
    append(1);
    let (mut live, first) = crate::meter::Tracking::start(tmp.path(), &path)?;
    let decisions = |x: &Value| {
        let now = x["pulse"]["last"].as_u64().unwrap() / 1000;
        let row = json!({"ref":"run","projectId":"p","project":"p","request":"r","execution":"e","tickets":["t"],"usage":{"pulse":x["pulse"],"meter":x["session"]},"pendingReceipt":false,"turn":1,"localPhase":"running","state":"running"});
        project("sessions", &json!({"scope":"s","items":[row]}), now)
    };
    assert!(decisions(&first).is_empty());
    let read = || {
        crate::meter::execute(
            tmp.path(),
            &json!({"action":"read","session":first["session"]}),
            None,
        )
    };
    append(2);
    live.tick(tmp.path())?;
    let alerts = decisions(&read()?);
    assert_eq!(alerts.len(), 1);
    assert!(alerts[0]["preview"].is_string());
    record(&db(tmp.path())?, text(&alerts[0], "token"), "copy", 1)?;
    append(3);
    live.tick(tmp.path())?;
    assert!(decisions(&read()?).is_empty());
    Ok(())
}
