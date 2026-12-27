use super::*;
use crate::Result as TestResult;
use std::io::Write;

#[test]
fn live_append_partial_reset_foreign_and_replacement() -> TestResult<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let path = dir.join("session.jsonl");
    fixture(&path, "parent")?;
    let mut f = File::options().append(true).open(&path)?;
    let (mut live, initial) = Tracking::start(dir, &path)?;
    assert_eq!(initial["totals"]["total"], 360);
    assert_eq!(live.status()["from"], 3);
    let event = |id: &str, n: u64| {
        json!({"type":"event_msg","payload":{"type":"token_count","info":{"response_id":id,"total_token_usage":{"input_tokens":n,"output_tokens":0,"cached_input_tokens":0,"reasoning_output_tokens":0}}}}).to_string()
    };
    writeln!(
        f,
        "{}",
        json!({"type":"response_item","payload":{"type":"function_call","name":"shell","call_id":"x"}})
    )?;
    let zero=json!({"type":"event_msg","payload":{"type":"token_count","info":{"response_id":"new","last_token_usage":{"input_tokens":0,"output_tokens":0,"cached_input_tokens":0,"reasoning_output_tokens":0}}}}).to_string();
    write!(f, "{}", &zero[..20])?;
    live.tick(dir)?;
    assert_eq!(live.status()["pending"], true);
    assert_eq!(live.status()["added"], Value::Null);
    writeln!(f, "{}", &zero[20..])?;
    live.tick(dir)?;
    assert_eq!(live.status()["added"], 0);
    writeln!(f, "{}", event("reset", 1))?;
    live.tick(dir)?;
    assert_eq!(live.status()["added"], Value::Null);
    let query = json!({"action":"read","session":initial["session"]});
    let observed = execute(dir, &query, None)?;
    let rebuilt = parse::read(open(&path)?, None)?;
    assert_eq!(observed["totals"], view(&rebuilt)["totals"]);
    assert_eq!(observed["warnings"], rebuilt["warnings"]);
    writeln!(
        f,
        "{}",
        json!({"type":"session_meta","payload":{"id":"child"}})
    )?;
    writeln!(f, "{}", event("child", 1234))?;
    assert!(live.tick(dir).is_err());
    assert_eq!(execute(dir, &query, None)?, observed);
    drop(f);
    fixture(&path, "parent")?;
    let (mut track, original) = Tracking::start(dir, &path)?;
    std::fs::rename(&path, dir.join("old.jsonl"))?;
    fixture(&path, "replaced")?;
    assert!(track.tick(dir).is_err());
    assert_eq!(execute(dir, &query, None)?, original);
    let (mut other, _) = Tracking::start(dir, &path)?;
    fixture(&path, "overwrite")?;
    assert!(other.tick(dir).is_err());
    Ok(())
}

pub(crate) fn fixture(path: &Path, id: &str) -> TestResult<()> {
    let mut f = File::create(path)?;
    writeln!(f, "{}", json!({"type":"session_meta","payload":{"id":id}}))?;
    for n in 1..=3 {
        writeln!(
            f,
            "{}",
            json!({"type":"turn_context","payload":{"turn_id":format!("turn{n}"),"model":"gpt-5"}})
        )?;
        writeln!(
            f,
            "{}",
            json!({"type":"event_msg","payload":{"type":"user_message","message":"secret text must not be stored"}})
        )?;
        writeln!(
            f,
            "{}",
            json!({"type":"event_msg","timestamp":format!("2026-03-21T11:00:0{n}Z"),"payload":{"type":"token_count","info":{"response_id":n.to_string(),"last_token_usage":{"input_tokens":100,"output_tokens":20,"cached_input_tokens":80,"reasoning_output_tokens":5}}}})
        )?;
    }
    Ok(())
}

#[test]
fn explicit_selection_rebuild_rotation_revoke_and_no_provider() -> TestResult<()> {
    let d = tempfile::tempdir()?;
    let path = d.path().join("chosen.jsonl");
    fixture(&path, "native-record-a")?;
    let run = |q: Value| execute(d.path(), &q, None);
    let load = |a: &str| execute(d.path(), &json!({"action":a}), Some(&path));
    assert!(run(json!({"action":"import","path":path})).is_err());
    assert!(run(json!({"action":"read","harness":"other"})).is_err());
    let mut s = load("import")?;
    assert_eq!(
        s["totals"],
        json!({"input":300,"cached":240,"uncached":60,"output":60,"reasoning":15,"total":360,"net":120})
    );
    for (n, title) in ["修复导入", "检查重复"].iter().enumerate() {
        let q = json!({"action":"correct","session":s["session"],"version":s["version"],"id":s["rows"][n]["id"],"category":"修复","issue":title});
        s = run(q.clone())?;
        assert!(run(q).is_err());
    }
    assert!(run(json!({"action":"analyze","session":s["session"],"version":s["version"],"endpoint":{"protocol":"compatible","port":9999},"model":"test"})).is_err());
    assert_eq!(run(json!({"action":"read"}))?, s);
    assert!(!s["preview"].to_string().contains("修复导入"));
    assert!(!s.to_string().contains("native-record-a") && !s.to_string().contains("secret text"));
    for action in ["import", "rebuild"] {
        let v = load(action)?;
        assert_eq!(v["rows"], s["rows"]);
        assert_eq!(v["rows"][2]["issue"], "未归类");
        assert_eq!(v["totals"], s["totals"]);
        s = v;
    }
    fixture(&path, "native-record-b")?;
    let b = load("import")?;
    assert_ne!(b["session"], s["session"]);
    assert_eq!(b["rows"][0]["issue"], "未归类");
    assert_eq!(run(json!({"action":"list"}))?.as_array().unwrap().len(), 2);
    run(json!({"action":"forget","session":s["session"],"version":s["version"]}))?;
    assert!(run(json!({"action":"read","session":s["session"]}))?.is_null());
    assert!(path.exists());
    Ok(())
}

#[test]
fn repeat_replay_correction_and_forget() -> TestResult<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("chosen.jsonl");
    fixture(&path, "private")?;
    let mut op = json!({"type":"event_msg","payload":{"type":"exec_command_end","command":["cat","secret-target"],"cwd":"secret-dir","exit_code":0}});
    let stream = std::fs::read_to_string(&path)?;
    let mut f = File::create(&path)?;
    for (i, line) in stream.lines().enumerate() {
        op["payload"]["call_id"] = json!(format!("op{i}"));
        if line.contains("token_count") {
            writeln!(f, "{op}")?;
        }
        writeln!(f, "{line}")?;
    }
    drop(f);
    let load = || execute(dir.path(), &json!({"action":"import"}), Some(&path));
    let a = load()?;
    assert_eq!(a["repeats"]["tokens"], 360);
    assert_eq!(
        a["repeats"]["sequences"][0]["events"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert!(!a.to_string().contains("secret-") && !a.to_string().contains("operations"));
    let b = execute(
        dir.path(),
        &json!({"action":"correct","version":a["version"],"session":a["session"],"id":a["rows"][0]["id"],"category":"测试","issue":"核对"}),
        None,
    )?;
    let c = load()?;
    assert_eq!(b["repeats"], c["repeats"]);
    assert_eq!(c["repeats"]["testTurns"], 1);
    assert_eq!(a["totals"], c["totals"]);
    execute(
        dir.path(),
        &json!({"action":"forget","session":a["session"],"version":c["version"]}),
        None,
    )?;
    assert!(
        execute(
            dir.path(),
            &json!({"action":"read","session":a["session"]}),
            None
        )?
        .is_null()
    );
    Ok(())
}

/// Opt in with an explicitly authorized, currently appending native file.
/// Never print paths, IDs, transcript content or unfiltered objects.
#[test]
#[ignore]
fn authorized_live_meter() -> TestResult<()> {
    let path = std::env::var_os("DECK_SELECTED_METER").ok_or("selection required")?;
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let (mut tracking, initial) = Tracking::start(dir, Path::new(&path))?;
    let size = |v: &Value| v["rows"].as_array().unwrap().len();
    println!("baseline rows={}", size(&initial));
    for _ in 0..90 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        tracking.tick(dir)?;
        if tracking.status()["responses"].as_u64().unwrap_or(0) > 0 {
            break;
        }
    }
    drop(tracking);
    let query = json!({"action":"read","session":initial["session"]});
    let report = execute(dir, &query, None)?;
    let rows = report["rows"].as_array().unwrap();
    let known = rows.iter().filter(|r| r["total"].is_u64()).count();
    let tools = rows
        .iter()
        .flat_map(|r| r["tools"].as_array().into_iter().flatten())
        .count();
    println!(
        "read after stop rows={} known={known} tool_categories={tools} warnings={}",
        rows.len(),
        report["warnings"].as_array().map_or(0, Vec::len)
    );
    assert_eq!(
        report["sourceInfo"]["models"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|m| m["known"].as_u64())
            .sum::<u64>(),
        known as u64
    );
    println!(
        "single={} cumulative={} version_known={}",
        report["sourceInfo"]["responses"],
        report["sourceInfo"]["cumulative"],
        report["sourceInfo"]["version"].is_string()
    );
    assert!(known > 0 && rows.len() > size(&initial));
    assert_eq!(
        report["pulse"]["all"]["count"].as_u64(),
        Some(rows.len() as u64)
    );
    assert!(report["pulse"]["all"]["count"].as_u64() > initial["pulse"]["all"]["count"].as_u64());
    assert_eq!(report["pulse"]["all"]["total"], report["totals"]["total"]);
    assert!(rows[size(&initial)..].iter().any(|r| r["total"].is_u64()));
    assert!(report["rows"] == execute(dir, &query, None)?["rows"]);
    execute(
        dir,
        &json!({"action":"forget","session":report["session"],"version":report["version"]}),
        None,
    )?;
    assert!(execute(dir, &query, None)?.is_null());
    tmp.close()?;
    Ok(())
}
