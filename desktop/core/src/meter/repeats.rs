//! Evidence for related responses, never a savings estimate. Only inspect
//! structured argv vectors. Do not parse shell strings, stderr or tool output.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn operation(session: &str, p: &Value, change: u64) -> Option<Value> {
    let argv = p["command"].as_array()?;
    let args = argv.iter().map(Value::as_str).collect::<Option<Vec<_>>>()?;
    let cwd = p["cwd"].as_str().filter(|s| !s.is_empty())?;
    let kind = match args.as_slice() {
        ["cargo", "test", "--workspace"] | ["go", "test", "./..."] => "full",
        ["cargo" | "go" | "npm", "test", ..] | ["pytest", ..] => "test",
        ["cargo" | "go", "build", ..] | ["npm", "run", "build", ..] => "build",
        ["cat" | "Get-Content" | "type", _] => "read",
        _ => return None,
    };
    let digest = |v: Value| format!("{:x}", Sha256::digest(json!([session, v]).to_string()));
    let result = match p["exit_code"].as_i64() {
        Some(0) => "ok",
        Some(_) => "failed",
        None => "unknown",
    };
    let code = p["error_code"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() < 64);
    let key = digest(json!([
        cwd,
        args,
        change,
        p["configuration_id"],
        p["hypothesis_id"]
    ]));
    Some(
        json!({"kind":kind,"key":key,"result":result,"error":code.map(|v|digest(json!(v))),"change":change}),
    )
}
pub(crate) fn review(rows: &[Value]) -> Value {
    let mut groups = BTreeMap::<&str, Vec<(&Value, &Value)>>::new();
    let mut tests = BTreeSet::new();
    let mut turns = BTreeSet::new();
    let mut related = BTreeSet::new();
    let mut sequences = vec![];
    for row in rows {
        let Some(turn) = row["turn"].as_u64() else {
            continue;
        };
        turns.insert(turn);
        if row["category"] == "测试" {
            tests.insert(turn);
        }
        for op in row["operations"].as_array().into_iter().flatten() {
            if row["manual"] != true && matches!(op["kind"].as_str(), Some("full" | "test")) {
                tests.insert(turn);
            }
            if let Some(key) = op["key"].as_str() {
                groups.entry(key).or_default().push((row, op));
            }
        }
    }
    for group in groups.into_values() {
        let mut seq: Vec<(&Value, &Value)> = vec![];
        let mut emit = |seq: &[(&Value, &Value)]| {
            if seq.len() < 2 {
                return;
            }
            let (_, first) = seq[0];
            let (_, last) = seq[seq.len() - 1];
            let failures = seq
                .iter()
                .filter(|(_, op)| op["result"] == "failed")
                .count();
            let recovered = failures > 0 && last["result"] == "ok";
            let same_error = failures >= 2
                && first["error"].is_string()
                && seq
                    .iter()
                    .filter(|(_, op)| op["result"] == "failed")
                    .all(|(_, op)| op["error"] == first["error"]);
            let events=seq.iter().map(|(r,op)|{
 related.insert(r["id"].as_str().unwrap_or("").to_owned());
 json!({"id":r["id"],"turn":r["turn"],"at":r["at"],"result":op["result"],"manual":r["manual"]==true})
 }).collect::<Vec<_>>();
            sequences.push(json!({"kind":first["kind"],"events":events,"recovered":recovered,"sameError":same_error,"afterChange":first["change"].as_u64().unwrap_or(0)>0,"failures":failures}));
        };
        for pair in group {
            let op = pair.1;
            if let Some((_, prev)) = seq.last()
                && ((prev["result"] == "failed"
                    && op["result"] == "failed"
                    && prev["error"] != op["error"])
                    || (prev["result"] != "failed" && op["result"] == "failed"))
            {
                emit(&seq);
                seq.clear();
            }
            seq.push(pair);
            if op["result"] == "ok" && seq.iter().any(|(_, v)| v["result"] == "failed") {
                emit(&seq);
                seq.clear();
            }
        }
        emit(&seq);
    }
    sequences.sort_by_key(|s| s["events"][0]["turn"].as_u64());
    let cost = rows
        .iter()
        .filter(|r| related.remove(r["id"].as_str().unwrap_or("")))
        .try_fold(0u64, |sum, r| {
            sum.checked_add(r["total"].as_u64()?)
                .filter(|n| *n < 1 << 53)
        });
    json!({"sequences":sequences,"testTurns":tests.len(),"turns":turns.len(),"tokens":cost})
}

#[test]
fn operation_sequences_are_private_and_not_double_counted() {
    let event = |command: Value, exit: i32, change: u64| {
        operation(
            "private",
            &json!({"command":command,"cwd":"secret","error_code":"E001","exit_code":exit}),
            change,
        )
        .unwrap()
    };
    let test = |exit| event(json!(["cargo", "test", "--workspace"]), exit, 1);
    let read = |path: &str| event(json!(["cat", path]), 0, 1);
    let build = event(json!(["cargo", "build"]), 0, 1);
    let mut rows = vec![
        json!({"id":"a","turn":1,"total":100,"operations":[test(1),read("secret"),build]}),
        json!({"id":"b","turn":2,"total":50,"operations":[test(1),read("secret"),build]}),
        json!({"id":"c","turn":3,"total":20,"operations":[test(0),read("different")]}),
        json!({"id":"d","turn":4,"total":10,"operations":[event(json!(["cargo","test","--workspace"]),0,2)]}),
    ];
    let v = review(&rows);
    assert_eq!(v["tokens"], 170);
    assert_eq!(v["sequences"].as_array().unwrap().len(), 3);
    assert!(
        v["sequences"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["sameError"] == true && s["recovered"] == true)
    );
    assert!(!v.to_string().contains("secret"));
    assert!(!v.to_string().contains("E001"));
    rows[1]["operations"][0]["error"] = "other".into();
    assert!(
        !review(&rows)["sequences"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["sameError"] == true)
    );
    assert!(
        operation(
            "s",
            &json!({"command":["pwsh","-Command","cargo test"],"cwd":"test"}),
            0
        )
        .is_none()
    );
}
