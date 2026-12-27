//! Local, overlapping evidence is never added to primary activity totals.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn array<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map_or(&[], Vec::as_slice)
}
use super::turns::millis;
fn window(rows: &[&Value], start: Option<i64>, end: Option<i64>) -> Value {
    let mut groups = BTreeMap::<&str, u64>::new();
    let mut count = 0;
    let mut known = 0;
    let mut total = 0u64;
    let mut failed = 0;
    let mut untimed = 0;
    for r in rows {
        let at = millis(&r["at"]);
        if at.is_none() {
            untimed += 1;
        }
        if start.is_some_and(|s| at.is_none_or(|t| t < s)) {
            continue;
        }
        count += 1;
        if r["failures"].as_u64().unwrap_or(0) > 0 {
            failed += 1
        }
        let Some(n) = r["total"].as_u64() else {
            continue;
        };
        if start.is_some() && r["usage_basis"] != "response" {
            continue;
        }
        let Some(next) = total.checked_add(n).filter(|n| *n < 1 << 53) else {
            return Value::Null;
        };
        known += 1;
        total = next;
        let category = match r["category"].as_str() {
            Some("开发" | "修复" | "调试") => "开发",
            Some("分析" | "理解") => "理解",
            Some("测试") => "测试",
            Some("环境") => "环境",
            Some("协作") => "协作",
            _ if r["manual"] != true && array(r, "tools") == [json!("read")] => "理解",
            _ if r["manual"] != true && array(r, "tools") == [json!("edit")] => "开发",
            _ => "未归类",
        };
        *groups.entry(category).or_default() += n;
    }
    json!({"start":start.or_else(||rows.iter().filter_map(|r|millis(&r["at"])).min()),"end":end,"count":count,"known":known,"total":(known>0).then_some(total),"groups":groups,"failed":failed,"untimed":untimed})
}

pub(crate) fn summarize(rows: &[Value], turns: &Value, repeats: &Value) -> Value {
    let mut seen = BTreeSet::new();
    let unique = rows
        .iter()
        .filter(|r| r["id"].as_str().is_some_and(|id| seen.insert(id)))
        .collect::<Vec<_>>();
    let end = unique.iter().filter_map(|r| millis(&r["at"])).max();
    let last = turns["progress"].as_i64();
    let all = window(&unique, None, end);
    let recent = end.map(|t| window(&unique, Some(t - 900000), end));
    let phase = last
        .filter(|p| end.is_some_and(|t| t > *p))
        .map(|p| window(&unique, Some(p + 1), end));
    let mut signals = vec![];
    for seq in array(repeats, "sequences") {
        let events = array(seq, "events");
        let Some(last_event) = events.last() else {
            continue;
        };
        let Some(at) = millis(&last_event["at"]) else {
            continue;
        };
        if seq["recovered"] == true
            || last.is_some_and(|t| t > at)
            || end.is_some_and(|t| t - at > 900000)
        {
            continue;
        }
        let kind = if seq["sameError"] == true && last_event["result"] == "failed" {
            "failure"
        } else if seq["kind"] == "full" && seq["afterChange"] == true {
            "full"
        } else {
            continue;
        };
        signals.push(json!({"kind":kind,"at":at,"events":events,"failures":seq["failures"]}));
    }
    signals.sort_by_key(|s| (s["kind"] != "failure", std::cmp::Reverse(s["at"].as_i64())));
    json!({"all":all,"recent":recent,"phase":phase,"signals":signals,"progress":last,"elapsed":turns["elapsed"],"after":turns["after"],"unassigned":turns["unassigned"],"last":end,"sequences":repeats["sequences"].as_array().map(Vec::len)})
}

pub(crate) fn reason(row: &Value, now: i64) -> (&'static str, u8) {
    let p = &row["usage"]["pulse"];
    let state = row["state"].as_str();
    if row["localPhase"] == "paused" {
        return ("委托已暂停", 3);
    }
    if matches!(state, Some("expired" | "offline" | "unknown" | "ended"))
        || row["expiry"].as_i64().is_some_and(|t| t <= now)
    {
        return ("缺少当前证据", 4);
    }
    if matches!(state, Some("waiting" | "idle"))
        || matches!(
            row["localPhase"].as_str(),
            Some("waiting" | "needs_input" | "review" | "merge" | "stopped")
        )
    {
        return ("等待中", 3);
    }
    if row["pendingReceipt"] == true
        || row["meterState"] == "shared"
        || p["last"]
            .as_i64()
            .is_none_or(|t| !(0..=900).contains(&(now - t / 1000)))
    {
        return ("缺少当前证据", 4);
    }
    match p["signals"]
        .get(0)
        .filter(|s| {
            s["at"]
                .as_i64()
                .is_some_and(|t| (0..=900).contains(&(now - t / 1000)))
        })
        .and_then(|s| s["kind"].as_str())
    {
        Some("failure") => ("需介入 · 同错未恢复", 0),
        Some("full") => ("值得查看 · 改动后反复全测", 1),
        _ if p["recent"]["failed"].as_u64().unwrap_or(0) > 0 => ("值得查看 · 近期失败", 1),
        _ if row["usage"]["partial"] == false
            && p["progress"]
                .as_i64()
                .is_some_and(|t| (0..=900).contains(&(now - t / 1000))) =>
        {
            ("未发现异常 · 近期有进展", 2)
        }
        _ => ("缺少当前证据", 4),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distribution_and_priority() {
        let mut rows = vec![
            json!({"id":"first","at":"2026-01-02T10:00:00Z","usage_basis":"response","total":1000,"category":"开发"}),
            json!({"id":"second","at":"2026-01-02T10:19:00Z","usage_basis":"response","total":7,"category":"测试","failures":1}),
            json!({"id":"third","at":"2026-01-02T10:20:00Z","usage_basis":"response","total":8,"category":"重试","failures":1}),
        ];
        rows.push(rows[1].clone());
        let end = millis(&rows[2]["at"]).unwrap();
        let turns = json!({"progress":end-90000,"elapsed":90,"after":15,"unassigned":0});
        let repeats = json!({"sequences":[{"sameError":true,"events":[{"id":"second","result":"failed","at":rows[1]["at"]},{"id":"third","result":"failed","at":rows[2]["at"]}]}]});
        let p = summarize(&rows, &turns, &repeats);
        assert_eq!(p["all"]["total"], 1015);
        assert_eq!(p["recent"]["total"], 15);
        assert_eq!(p["recent"]["groups"], json!({"测试":7,"未归类":8}));
        assert_eq!(p["phase"]["failed"], 2);
        let mut row = json!({"usage":{"pulse":p,"partial":false},"state":"running"});
        assert_eq!(reason(&row, end / 1000).1, 0);
        assert_eq!(reason(&row, end / 1000 + 901).1, 4);
        row["localPhase"] = json!("paused");
        assert_eq!(reason(&row, end / 1000).1, 3);
        row["localPhase"] = json!("running");
        row["meterState"] = json!("shared");
        assert_eq!(reason(&row, end / 1000).1, 4);
        row["meterState"] = json!("bound");
        row["pendingReceipt"] = json!(true);
        assert_eq!(reason(&row, end / 1000).1, 4);
        row["pendingReceipt"] = json!(false);
        row["state"] = json!("expired");
        assert_eq!(reason(&row, end / 1000).1, 4);
        let mut fixed = rows.clone();
        fixed[2]["category"] = json!("环境");
        fixed[2]["manual"] = json!(true);
        let updated = summarize(&fixed, &turns, &repeats);
        assert_eq!(updated["all"]["total"], p["all"]["total"]);
        assert_eq!(updated["recent"]["groups"]["环境"], 8);
        let mut recovered = repeats.clone();
        recovered["sequences"][0]["recovered"] = json!(true);
        assert_eq!(summarize(&rows, &turns, &recovered)["signals"], json!([]));
        assert!(summarize(&rows, &Value::Null, &repeats)["phase"].is_null());
    }

    #[test]
    fn session_replay() -> crate::Result<()> {
        use super::super::execute;
        use std::io::Write;
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        for kind in ["success", "retry", "regression", "heartbeat"] {
            let path = dir.join(format!("{kind}.jsonl"));
            let mut f = std::fs::File::create(&path)?;
            writeln!(
                f,
                "{}",
                json!({"type":"session_meta","payload":{"id":kind,"cli_version":"0.1.0"}})
            )?;
            for i in 1..=4 {
                let time = format!("2026-01-02T00:{:02}:00Z", i * 6);
                let event =
                    |payload: Value| json!({"type":"event_msg","payload":payload,"timestamp":time});
                writeln!(
                    f,
                    "{}",
                    json!({"type":"turn_context","payload":{"model":"gpt-5","turn_id":format!("turn-{i}")}})
                )?;
                if kind == "heartbeat" {
                    writeln!(f, "{}", event(json!({"type":"heartbeat"})))?;
                    continue;
                }
                if kind == "success" || (kind == "regression" && i == 1) {
                    writeln!(
                        f,
                        "{}",
                        event(
                            json!({"type":"patch_apply_end","call_id":format!("p-{i}"),"changes":{"fixture.rs":{}},"success":true})
                        )
                    )?;
                }
                if kind == "retry" || kind == "regression" {
                    let cmd = if kind == "retry" {
                        json!(["cargo", "build"])
                    } else {
                        json!(["cargo", "test", "--workspace"])
                    };
                    writeln!(
                        f,
                        "{}",
                        event(
                            json!({"type":"exec_command_end","command":cmd,"cwd":"isolated","call_id":format!("x-{i}"),"exit_code":if kind=="retry"{1}else{0},"error_code":if kind=="retry"{"build_failure"}else{""}})
                        )
                    )?;
                }
                let n = if kind == "success" { 20000 * i } else { 5 };
                writeln!(
                    f,
                    "{}",
                    event(
                        json!({"type":"token_count","info":{"response_id":format!("reply-{i}"),"last_token_usage":{"input_tokens":n,"output_tokens":5,"reasoning_output_tokens":0,"cached_input_tokens":3}}})
                    )
                )?;
            }
            drop(f);
            let x = execute(dir, &json!({"action":"import"}), Some(&path))?;
            let y = execute(dir, &json!({"action":"import"}), Some(&path))?;
            assert!(x["totals"] == y["totals"] && x["repeats"] == y["repeats"]);
            let p = &x["pulse"];
            let now = p["last"].as_i64().unwrap_or(0) / 1000;
            let row = json!({"usage":{"pulse":p,"partial":false},"state":"running"});
            let (reason, rank) = reason(&row, now);
            assert_eq!(
                rank,
                match kind {
                    "retry" => 0,
                    "regression" => 1,
                    "success" => 2,
                    _ => 4,
                }
            );
            assert_eq!(p["all"]["total"], x["totals"]["total"]);
            if kind != "heartbeat" {
                assert_eq!(p["recent"]["count"], 3);
                assert_eq!(p["all"]["count"], 4);
            }
            println!("{} {}", kind, reason);
            let seq = &x["repeats"]["sequences"];
            let progress = &x["turnReview"]["progress"];
            match kind {
                "success" => assert!(
                    progress.is_i64() && seq == &json!([]) && x["totals"]["total"] == 200020
                ),
                "retry" => assert!(
                    seq[0]["sameError"] == true
                        && seq[0]["failures"] == 4
                        && seq[0]["recovered"] == false
                ),
                "regression" => assert!(
                    seq[0]["kind"] == "full"
                        && seq[0]["afterChange"] == true
                        && x["repeats"]["testTurns"] == 4
                ),
                _ => assert!(progress.is_null() && x["totals"]["total"].is_null()),
            }
            println!(
                "{kind} total={} progress={} sequences={} failures={}",
                x["totals"]["total"],
                progress.is_i64(),
                seq.as_array().unwrap().len(),
                seq.get(0)
                    .map(|s| s["failures"].as_u64().unwrap_or(0))
                    .unwrap_or(0)
            );
            execute(
                dir,
                &json!({"action":"forget","session":y["session"],"version":y["version"]}),
                None,
            )?;
        }
        assert_eq!(execute(dir, &json!({"action":"list"}), None)?, json!([]));
        temp.close()?;
        Ok(())
    }
}
