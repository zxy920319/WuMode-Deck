use super::*;
use crate::overview::decisions::handoff;
use std::collections::HashSet;

const PREVIEW: &str =
    "请回到原工单目标，核对模型重构排除项。若确需扩大范围，请先说明原因并在原票取得授权。";
fn exclusion(policy: &Value) -> Option<&str> {
    policy["clauses"].as_array()?.iter().find_map(|r| {
        let line = r["text"].as_str()?;
        let normalized = line.trim().trim_end_matches(['。', '.']).to_lowercase();
        (r["source"] == "out_of_scope"
            && matches!(
                normalized.as_str(),
                "模型重构"
                    | "数据模型重构"
                    | "数据层重构"
                    | "重构数据模型"
                    | "不做模型重构"
                    | "不重构数据模型"
                    | "不做数据层重构"
                    | "禁止模型重构"
                    | "model refactoring"
                    | "data model refactoring"
                    | "no model refactoring"
            ))
        .then_some(line)
    })
}
fn unique(c: &Connection, request: &str, info: &Value) -> Result<bool> {
    let mut stmt = c.prepare(
        "SELECT request,result FROM mobile_runs WHERE request<>? AND result IS NOT NULL",
    )?;
    let mut rows = stmt.query([request])?;
    while let Some(row) = rows.next()? {
        let other = history::read(row.get_ref(0)?.as_str()?, row.get_ref(1)?.as_blob()?)?;
        if other["session"] == info["session"]
            || other["tree"]["identity"] == info["tree"]["identity"]
            || other["checkout"]
                .as_str()
                .is_some_and(|p| p.eq_ignore_ascii_case(info["checkout"].as_str().unwrap_or("")))
        {
            return Ok(false);
        }
    }
    Ok(true)
}
fn match_rows(
    s: &Value,
    proofs: &HashSet<String>,
    started: u64,
    version: &str,
    now: u64,
) -> Vec<Value> {
    let mut found = Vec::new();
    if s["_state"]["mixed"] == true {
        return found;
    }
    let mut seen = HashSet::new();
    for row in s["rows"].as_array().into_iter().flatten().rev() {
        let Some(id) = row["id"].as_str() else {
            continue;
        };
        if !seen.insert(id) || row["known_turn"] != true {
            continue;
        }
        let Some(at) = crate::meter::turns::millis(&row["at"]) else {
            continue;
        };
        let hits = row["operations"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|op| {
                op["kind"] == "model_change"
                    && op["proof"].as_str().is_some_and(|p| proofs.contains(p))
                    && op["at"].as_u64().is_some_and(|t| {
                        t / 1000 >= started
                            && t / 1000 <= now
                            && at >= 0
                            && t <= at as u64
                            && at as u64 / 1000 <= now
                    })
            })
            .collect::<Vec<_>>();
        if hits.is_empty() {
            continue;
        }
        let token = digest(json!(["scope", version, id, hits]));
        let total = if row["usage_basis"] == "response" {
            row["total"].as_u64()
        } else {
            None
        };
        found.push(json!({"token":token,"source":"scope","preview":PREVIEW,"targets":[{"id":token}],"expiry":now+60,"at":at,"turn":row["turn"],"changes":hits.len(),"tokens":total}));
    }
    found
}

fn evidence(
    dir: &Path,
    c: &Connection,
    b: &Binding,
    info: &Value,
    q: &Value,
    version: &str,
    now: u64,
) -> Option<Vec<Value>> {
    let request = q["request"].as_str()?;
    let native = info["session"].as_str()?;
    let tree = &info["tree"];
    if info["agent"] != "codex"
        || !uuid(native)
        || info["hub_session"] == native
        || info["client"] == native
        || info["project"] != b.project
        || info["unsent"].is_object()
        || tree["identity"].is_null()
        || tree["root"] != info["checkout"]
        || tree["branch"] != info["branch"]
        || tree["head"] != info["mergeBase"]
        || !unique(c, request, info).ok()?
    {
        return None;
    }
    let phase: String = c
        .query_row(
            "SELECT phase FROM mobile_runs WHERE request=?",
            [request],
            |r| r.get(0),
        )
        .ok()?;
    if !matches!(
        phase.as_str(),
        "paused" | "needs_input" | "review" | "waiting" | "retryable"
    ) && !(phase == "running" && history::active(request))
    {
        return None;
    }
    let key = format!("{:x}", sha2::Sha256::digest(native.as_bytes()));
    let s = crate::meter::for_session(dir, &key)?;
    let files = s["rows"]
        .as_array()?
        .iter()
        .flat_map(|r| r["operations"].as_array().into_iter().flatten())
        .filter_map(|op| op["file"].as_str().map(String::from))
        .collect::<HashSet<_>>();
    if files.is_empty() {
        return None;
    }
    let pin = TaskTree::reopen_mobile(dir, &b.repo, tree, &|| true).ok()?;
    let proofs = crate::overview::trees::model_changes(
        &b.repo,
        &pin,
        &key,
        tree["head"].as_str()?,
        tree["branch"].as_str()?,
        &files,
    )?;
    pin.check(&|| true).ok()?;
    Some(match_rows(
        &s,
        &proofs,
        info["started"].as_u64()?,
        version,
        now,
    ))
}
fn feedback(c: &Connection, mut rows: Vec<Value>, q: &Value, now: u64) -> Result<Value> {
    handoff::hide_expected(c, &mut rows)?;
    if q["action"] == "scope_feedback" {
        let until = q["expiry"]
            .as_u64()
            .filter(|t| *t > now && *t <= now + 60)
            .ok_or("expired")?;
        let row = rows
            .iter()
            .find(|r| r["token"] == q["token"] && q["target"] == digest(json!([r["token"], until])))
            .ok_or("changed")?;
        let mode = match q["mode"].as_str() {
            Some(m @ ("copy" | "expected")) if q["confirm"] == true => m,
            _ => return Err("confirmation".into()),
        };
        handoff::record(c, row["token"].as_str().ok_or("id")?, mode, now)?;
        return Ok(json!({"preview":PREVIEW,"expected":mode=="expected","sent":false}));
    }
    for row in &mut rows {
        row["targets"][0]["id"] = json!(digest(json!([row["token"], row["expiry"]])));
    }
    Ok(json!({"items":rows,"sent":false}))
}
pub(super) fn review(
    dir: &Path,
    c: &Connection,
    b: &Binding,
    info: &Value,
    q: &Value,
    policy: &Value,
    version: &str,
) -> Result<Value> {
    let now = std::time::UNIX_EPOCH.elapsed()?.as_secs();
    let clause = exclusion(policy);
    let rows = clause
        .and_then(|_| evidence(dir, c, b, info, q, version, now))
        .unwrap_or_default();
    let mut out = feedback(c, rows, q, std::time::UNIX_EPOCH.elapsed()?.as_secs())?;
    if q["action"] == "scope_review" {
        out["clause"] = json!(clause);
        out["goal"] = policy["clauses"]
            .as_array()
            .and_then(|a| a.iter().find(|r| r["source"] == "goal"))
            .map(|r| r["text"].clone())
            .unwrap_or_default();
        out["ticket"] = info["ticket"].clone();
        out["project"] = json!(b.project);
        out["scope"] = b.session_sources(
            c,
            info["pairing"].as_str().ok_or("missing pairing")?,
            None,
        )?["scope"]
            .clone();
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
