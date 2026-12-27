use super::*;
use std::collections::{BTreeMap, BTreeSet};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
pub(super) fn millis(at: &Value) -> Option<i64> {
    let t = OffsetDateTime::parse(at.as_str()?, &Rfc3339).ok()?;
    i64::try_from(t.unix_timestamp_nanos() / 1_000_000).ok()
}
pub(crate) fn review(s: &Value) -> Value {
    let mut groups = BTreeMap::<(u64, &str), Vec<&Value>>::new();
    let mut seen = BTreeSet::new();
    let mut after = vec![];
    let mut missing = 0;
    let progress = s["_state"]["progress_at"].as_i64();
    let activity = s["_state"]["activity_at"].as_i64();
    for r in s["rows"].as_array().into_iter().flatten() {
        let Some(id) = r["id"].as_str() else { continue };
        if !seen.insert(id) {
            continue;
        }
        groups
            .entry((
                r["turn"].as_u64().unwrap_or(0),
                r["model"].as_str().unwrap_or(""),
            ))
            .or_default()
            .push(r);
        if let Some(start) = progress {
            match millis(&r["at"]) {
                Some(t) if t > start && r["usage_basis"] == "response" && r["total"].is_u64() => {
                    after.push(r)
                }
                Some(t) if t <= start => (),
                _ => missing += 1,
            }
        }
    }
    let mut items = vec![];
    for metric in ["uncached", "output"] {
        let mut history = BTreeMap::<&str, Vec<(u64, u64)>>::new();
        for (&(turn, model), rows) in &groups {
            let reference = history.entry(model).or_default();
            let mut sorted = reference.iter().rev().take(3).copied().collect::<Vec<_>>();
            sorted.sort_by_key(|x| x.1);
            let valid = turn > 0
                && !matches!(model, "" | "未知")
                && rows.iter().all(|r| {
                    r["known_turn"] == true
                        && matches!(r["usage_basis"].as_str(), Some("response" | "cumulative"))
                });
            let covered = rows.iter().filter(|r| r[metric].is_u64()).count();
            let current = rows.iter().try_fold(0u64, |acc, r| {
                acc.checked_add(r[metric].as_u64()?)
                    .filter(|n| *n < 1 << 53)
            });
            let baseline = if valid && current.is_some() && sorted.len() == 3 {
                Some(sorted[1].1)
            } else {
                None
            };
            let pair = current.zip(baseline);
            let reason = if !valid {
                "轮次、模型或累计起点不可靠"
            } else if current.is_none() {
                "计量不完整"
            } else if baseline.is_none() {
                "不足三个可比轮次"
            } else if baseline == Some(0) {
                "基线为零"
            } else {
                ""
            };
            items.push(json!({"metric":metric,"turn":turn,"model":model,"covered":covered,"current":current,"baseline":baseline,"reason":reason,
 "delta":pair.map(|(v,b)|v as i64-b as i64),"multiple":pair.filter(|(_,b)|*b>0).map(|(v,b)|v as f64/b as f64),
 "refs":sorted.iter().map(|(t,v)|json!({"turn":t,"value":v})).collect::<Vec<_>>(),
 "ids":rows.iter().map(|r|&r["id"]).collect::<Vec<_>>() }));
            if valid && let Some(n) = current {
                reference.push((turn, n));
            }
        }
    }
    items.sort_by_key(|r| std::cmp::Reverse(r["delta"].as_i64()));
    let total = progress.and_then(|_| {
        after.iter().try_fold(0u64, |n, r| {
            n.checked_add(r["total"].as_u64()?).filter(|n| *n < 1 << 53)
        })
    });
    json!({"items":items,"progress":progress,"activity":activity,"after":total,"unassigned":missing,
 "afterIds":after.iter().map(|r|&r["id"]).collect::<Vec<_>>(),"elapsed":activity.zip(progress).and_then(|(a,p)|(a>=p).then_some((a-p)/1000))})
}
#[test]
fn turn_median_progress_and_models() {
    let mut rows = vec![];
    for (i, n) in [90, 100, 110, 1000, 0].into_iter().enumerate() {
        rows.push(json!({"id":i.to_string(),"turn":i+1,"known_turn":true,"at":format!("2026-01-01T00:00:0{i}Z"),"model":"gpt-5","usage_basis":"response","uncached":n,"output":0,"total":n}));
    }
    rows[4]["model"] = "gpt-6".into();
    rows.push(rows[3].clone());
    let mut s = json!({"rows":rows,"_state":{"progress_at":millis(&json!("2026-01-01T00:00:02Z")),"activity_at":millis(&json!("2026-01-01T00:00:08Z"))}});
    let v = review(&s);
    let first = &v["items"][0];
    assert_eq!(first["delta"], 900);
    assert_eq!(first["multiple"], 10.0);
    assert_eq!(first["baseline"], 100);
    assert_eq!(v["elapsed"], 6);
    assert_eq!(v["after"], 1000);
    assert!(
        v["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["model"] == "gpt-6")
            .all(|r| r["baseline"].is_null())
    );
    s["rows"][3]["usage_basis"] = "reset".into();
    s["rows"].as_array_mut().unwrap().pop();
    assert_eq!(review(&s)["after"], 0);
    assert_eq!(review(&s)["unassigned"], 1);
}

#[test]
fn late_progress_is_event_timed_and_failures_do_not_refresh_it() -> crate::Result<()> {
    use std::io::Write;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("turn.jsonl");
    tests::fixture(&path, "demo")?;
    let mut file = File::options().append(true).open(&path)?;
    let patch = |n| json!({"type":"event_msg","timestamp":format!("2026-03-21T11:00:0{n}Z"),"payload":{"type":"patch_apply_end","success":true,"call_id":format!("p{n}"),"changes":{"sample":{}}}});
    for event in [
        patch(1),
        json!({"type":"event_msg","timestamp":"2026-03-21T11:00:05Z","payload":{"type":"exec_command_end","exit_code":1}}),
        json!({"type":"event_msg","timestamp":"2026-03-21T11:00:06Z","payload":{"type":"heartbeat"}}),
        patch(1),
    ] {
        writeln!(file, "{event}")?;
    }
    let read = || execute(dir.path(), &json!({"action":"import"}), Some(&path));
    let first = read()?;
    assert_eq!(first["turnReview"]["after"], 240);
    assert_eq!(first["turnReview"]["elapsed"], 5);
    writeln!(file, "{}", patch(2))?;
    let second = read()?;
    assert_eq!(second["turnReview"]["after"], 120);
    assert_eq!(
        second["turnReview"],
        execute(dir.path(), &json!({"action":"rebuild"}), Some(&path))?["turnReview"]
    );
    Ok(())
}
