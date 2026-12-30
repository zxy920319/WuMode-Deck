//! A local budget is a projection of sealed runner receipts. Never debit on a
//! read, a Hub retry, a transcript import or a label change.
use super::parse::turn_count;
use crate::{
    Result,
    tools::mobile::{Binding, history},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const MAX: u64 = 1_000_000_000_000;

#[cfg(test)]
mod tests;

fn model_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.bytes()
            .all(|n| n.is_ascii_alphanumeric() || b"-_.:/".contains(&n))
}

// Only the pinned adapter's own completed event can supply counters.
// Unknown is intentionally distinct from an explicitly reported zero.
pub(crate) fn usage(bytes: &[u8]) -> Value {
    let line = bytes
        .split(|&b| b == b'\n')
        .rev()
        .find(|line| !line.iter().all(u8::is_ascii_whitespace));
    let Some(event) = line
        .filter(|v| crate::unique::check(v).is_ok())
        .and_then(|v| serde_json::from_slice::<Value>(v).ok())
    else {
        return Value::Null;
    };
    if event["type"] != "turn.completed" || !event["error"].is_null() {
        return Value::Null;
    }
    let Some(mut count) = turn_count(&event["usage"]) else {
        return Value::Null;
    };
    let mut names = BTreeSet::new();
    for line in bytes.split(|&b| b == b'\n') {
        // Inspect only native event metadata, never model-produced item text.
        if !line.windows(7).any(|s| s == b"\"model\"") {
            continue;
        }
        let Ok(ev) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        if matches!(
            ev["type"].as_str(),
            Some("turn.started" | "turn.completed" | "thread.started")
        ) && let Some(s) = ev["model"].as_str()
        {
            names.insert(super::parse::model(s));
        }
    }
    if names.len() == 1 && !names.contains("未知") {
        count["model"] = json!(names.first());
    }
    count
}

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Policy {
    #[serde(default)]
    tokens: u64,
    #[serde(default)]
    cents: u64,
    #[serde(default)]
    pause: bool,
    #[serde(default)]
    price: Option<Rate>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Rate {
    model: String,
    input: u64,
    cached: u64,
    output: u64,
}

impl Policy {
    fn valid(&self) -> bool {
        self.tokens <= MAX
            && self.cents <= MAX
            && self.price.as_ref().is_none_or(|p| {
                model_name(&p.model)
                    && p.input.max(p.output).max(p.cached) <= MAX
                    && p.input.max(p.output) > 0
            })
    }
}
fn digest(v: &Value) -> String {
    format!("{:x}", Sha256::digest(v.to_string().as_bytes()))
}
fn db(c: &Connection) -> Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS execution_budgets (
        scope TEXT PRIMARY KEY, version INTEGER NOT NULL, preference BLOB NOT NULL
    )",
    )?;
    Ok(())
}
fn policy(c: &Connection, key: &str) -> Result<(u64, Policy)> {
    let saved: Option<(u64, Vec<u8>)> = c
        .query_row(
            "SELECT version,preference FROM execution_budgets WHERE scope=?",
            [key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((v, bytes)) = saved {
        let p: Policy = serde_json::from_value(history::read(key, &bytes)?)?;
        if !p.valid() {
            return Err("invalid policy".into());
        }
        return Ok((v, p));
    }
    Ok((0, Policy::default()))
}
fn save(c: &Connection, key: &str, v: u64, p: &Policy) -> Result<()> {
    if !p.valid() {
        return Err("invalid policy".into());
    }
    let sealed = history::seal(key, &serde_json::to_value(p)?)?;
    let changed = if v == 0 {
        c.execute(
            "INSERT OR IGNORE INTO execution_budgets VALUES(?,1,?)",
            params![key, sealed],
        )?
    } else {
        c.execute("UPDATE execution_budgets SET version=version+1, preference=? WHERE scope=? AND version=?",params![sealed,key,v])?
    };
    if changed != 1 {
        return Err("budget changed".into());
    }
    Ok(())
}

#[derive(Default)]
struct Totals {
    runs: usize,
    metered: usize,
    attempts: usize,
    known: usize,
    priced: usize,
    tokens: u64, // includes cached inputs
    cost: u128,  // USD trillionths, calculated from microdollars per million
    since: Option<u64>,
    until: Option<u64>,
    models: BTreeSet<String>,
    unknown_model: bool,
}
impl Totals {
    fn add(&mut self, info: &Value, p: &Policy) -> Result<()> {
        self.runs += 1;
        let before = self.known;
        for receipt in info["budgetTurns"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
        {
            self.attempts += 1;
            if let Some(at) = receipt["at"].as_u64() {
                self.since = Some(self.since.map_or(at, |n| n.min(at)));
                self.until = Some(self.until.map_or(at, |n| n.max(at)));
            }
            let u = &receipt["usage"];
            let Some(n) = u["total"].as_u64() else {
                continue;
            };
            self.known += 1;
            self.tokens = self
                .tokens
                .checked_add(n)
                .filter(|n| *n < 1 << 53)
                .ok_or("invalid total")?;
            if let Some(m) = u["model"].as_str() {
                self.models.insert(m.to_owned());
            } else {
                self.unknown_model = true
            }
            let Some(rate) = p.price.as_ref().filter(|r| u["model"] == r.model) else {
                continue;
            };
            let (Some(i), Some(c), Some(o)) = (
                u["input"].as_u64(),
                u["cached"].as_u64(),
                u["output"].as_u64(),
            ) else {
                continue;
            };
            if c > i || i.checked_add(o) != Some(n) {
                continue;
            }
            self.priced += 1;
            self.cost += (i - c) as u128 * rate.input as u128
                + c as u128 * rate.cached as u128
                + o as u128 * rate.output as u128;
        }
        self.metered += usize::from(self.known > before);
        Ok(())
    }
    fn level(&self, p: &Policy, remote: u64) -> (&'static str, bool) {
        let local_limit = p.tokens > 0 && self.tokens >= p.tokens
            || p.cents > 0 && self.cost >= u128::from(p.cents) * 10_000_000_000;
        let remote_limit = remote > 0 && self.tokens >= remote;
        if local_limit || remote_limit {
            return (
                "reached",
                remote_limit
                    || (remote > 0 && self.known < self.attempts)
                    || p.pause && local_limit,
            );
        }
        let missing = self.known < self.attempts;
        if missing && (p.tokens > 0 || remote > 0) || self.priced < self.attempts && p.cents > 0 {
            return ("incomplete", missing && remote > 0 || p.pause);
        }
        if [p.tokens, remote]
            .iter()
            .any(|b| *b > 0 && self.tokens * 5 >= b * 4)
            || p.cents > 0 && self.cost >= u128::from(p.cents) * 8_000_000_000
        {
            return ("near", false);
        }
        ("normal", false)
    }
}

fn keys(binding: &Value, ticket: &Value, request: &str) -> [String; 3] {
    // Do not mix other devices, grants, or re-bound projects.
    let project = digest(&json!([
        binding["project"],
        binding["device"],
        binding["grant"],
        binding["github"]
    ]));
    [
        project.clone(),
        digest(&json!([project, ticket])),
        digest(&json!([project, ticket, request])),
    ]
}

fn runs(
    c: &Connection,
    binding: &Value,
    mut add: impl FnMut(&str, &Value) -> Result<()>,
) -> Result<()> {
    if !c.table_exists(None, "mobile_runs")? {
        return Ok(());
    }
    let mut statement=c.prepare("SELECT request,ticket,execution,result FROM mobile_runs WHERE execution IS NOT NULL AND result IS NOT NULL ORDER BY rowid DESC")?;
    let mut rows = statement.query([])?;
    let project = keys(binding, &Value::Null, "")[0].clone();
    while let Some(row) = rows.next()? {
        let request = row.get_ref(0)?.as_str()?;
        let Ok(mut info) = history::read(request, row.get_ref(3)?.as_blob()?) else {
            continue;
        };
        if info["project"] == binding["project"]
            && info["ticket"] == row.get_ref(1)?.as_str()?
            && info["execution"] == row.get_ref(2)?.as_str()?
            && keys(&info["binding"], &Value::Null, "")[0] == project
        {
            // While a turn is still running, a missing final counter is not a
            // failure. After interruption its unresolved receipt remains visible.
            if history::active(request)
                && let Some(entries) = info["budgetTurns"].as_object_mut()
            {
                entries.retain(|_, r| r.get("usage").is_some());
            }
            add(request, &info)?;
        }
    }
    Ok(())
}

pub(crate) fn start(info: &mut Value, id: &str) -> Result<()> {
    let at = std::time::UNIX_EPOCH.elapsed()?.as_secs();
    if info["budgetTurns"][id].is_object() {
        return Err("duplicate invocation".into());
    }
    info["budgetTurns"][id] = json!({"at":at});
    Ok(())
}

pub(crate) fn check(
    c: &Connection,
    request: &str,
    current: &Value,
) -> Result<(&'static str, bool)> {
    db(c)?;
    let scope = keys(&current["binding"], &current["ticket"], request);
    let mut result = ("normal", false);
    for (i, key) in scope.iter().enumerate() {
        let (_, p) = policy(c, key)?;
        let remote = if i == 2 {
            current["tokenBudget"].as_u64().unwrap_or(0)
        } else {
            0
        };
        if p.tokens == 0 && p.cents == 0 && remote == 0 {
            continue;
        }
        let mut totals = Totals::default();
        totals.add(current, &p)?;
        if i != 2 {
            runs(c, &current["binding"], |id, info| {
                if request != id && (i == 0 || current["ticket"] == info["ticket"]) {
                    totals.add(info, &p)?
                }
                Ok(())
            })?;
        }
        let verdict = totals.level(&p, remote);
        if verdict.1 {
            return Ok(verdict);
        }
        if verdict.0 != "normal" {
            result = verdict
        }
    }
    Ok(result)
}

pub(crate) fn execute(dir: &Path, q: &Value) -> Result<Value> {
    let Some(b) = crate::model_settings::assistant::budget_binding(dir)? else {
        return Ok(json!({"items":[]}));
    };
    let mut c = crate::store::control(dir)?;
    let tx = c.transaction()?;
    db(&tx)?;
    let data = view(&tx, &b, q)?;
    tx.commit()?;
    Ok(data)
}
/// Only expose limits for a registered execution in the current binding.
/// The main window receives no price book, scope keys or model history.
pub(crate) fn annotate(dir: &Path, history: &mut Value) -> Result<()> {
    let Some(rows) = history.as_array_mut() else {
        return Ok(());
    };
    if !rows
        .iter()
        .any(|r| r["execution"].is_string() && r["phase"] != "done")
    {
        return Ok(());
    }
    let Some(b) = crate::model_settings::assistant::budget_binding(dir)? else {
        return Ok(());
    };
    let mut c = crate::store::control(dir)?;
    let tx = c.transaction()?;
    if !tx.table_exists(None, "execution_budgets")? {
        return Ok(());
    }
    let previews = view(&tx, &b, &json!({"action":"preview_delegations"}))?;
    for row in rows {
        let Some(id) = row["request"].as_str() else {
            continue;
        };
        let Some(preview) = previews.get(id) else {
            continue;
        };
        if row["execution"].is_string()
            && row["execution"] == preview["execution"]
            && row["project"] == b.project
            && row["ticket"] == preview["ticket"]
            && row["phase"] != "done"
        {
            row["budget"] = preview["rules"].clone();
        }
    }
    Ok(())
}
fn view(c: &Connection, b: &Binding, q: &Value) -> Result<Value> {
    let binding = serde_json::to_value(b)?;
    let mut rows = BTreeMap::new();
    let mut labels = vec![];
    let project = keys(&binding, &Value::Null, "")[0].clone();
    let mut saved = false;
    let mut ensure = |key: &str, level: &str, label: &str, remote: u64| -> Result<()> {
        if rows.contains_key(key) {
            return Ok(());
        }
        if q["action"] == "save_budget" && q["scope"] == key {
            save(
                c,
                key,
                q["version"].as_u64().ok_or("no revision")?,
                &serde_json::from_value(q["policy"].clone())?,
            )?;
            saved = true;
        }
        let (version, p) = policy(c, key)?;
        labels.push((
            key.to_owned(),
            level.to_owned(),
            label.to_owned(),
            remote,
            version,
        ));
        rows.insert(key.to_owned(), (p, Totals::default()));
        Ok(())
    };
    ensure(&project, "project", b.name(), 0)?;
    let mut records = vec![];
    let mut locators = BTreeMap::new();
    let mut requests = Vec::new();
    runs(c, &binding, |id, info| {
        let scopes = keys(&binding, &info["ticket"], id);
        for key in &scopes {
            locators.entry(key.clone()).or_insert_with(|| id.to_owned());
        }
        let label = info["key"]
            .as_str()
            .unwrap_or_else(|| info["ticket"].as_str().unwrap_or(""));
        ensure(&scopes[1], "ticket", label, 0)?;
        ensure(
            &scopes[2],
            "run",
            &format!("{label} · {}", id.chars().take(8).collect::<String>()),
            info["tokenBudget"].as_u64().unwrap_or(0),
        )?;
        if q["action"] == "preview_delegations" {
            requests.push((
                id.to_owned(),
                scopes.clone(),
                info["execution"].clone(),
                info["ticket"].clone(),
            ));
        }
        records.push((scopes, json!({"budgetTurns":info["budgetTurns"]})));
        Ok(())
    })?;
    if q["action"] == "save_budget" && !saved {
        return Err("scope changed".into());
    }
    for (scopes, record) in records {
        for scope in scopes {
            let (p, total) = rows.get_mut(&scope).ok_or("unknown scope")?;
            total.add(&record, p)?;
        }
    }
    let mut items = vec![];
    let mut rules = BTreeMap::new();
    for (key, level, label, remote, version) in labels {
        let (p, v) = rows.remove(&key).ok_or("unknown scope")?;
        let (status, pause) = v.level(&p, remote);
        if q["action"] == "preview_delegations" {
            if p.tokens > 0 || p.cents > 0 || remote > 0 {
                rules.insert(key,json!({"level":level,"limit":p.tokens,"cents":p.cents,"remote":remote,
                  "stop":p.pause,"paused":pause,"status":status,"missing":v.known<v.attempts || (p.cents>0 && v.priced<v.attempts)}));
            }
            continue;
        }
        items.push(json!({"scope":key,"request":locators.get(&key),"level":level,"label":label,"version":version,"policy":p,"remote":remote,
        "runs":v.runs,"metered":v.metered,"attempts":v.attempts,"known":v.known,"priced":v.priced,
        "tokens":(v.known>0).then_some(v.tokens),"usd":(v.priced>0).then_some(v.cost as f64/1e12),
        "since":v.since,"until":v.until,"models":v.models,"unknownModel":v.unknown_model,"status":status,"pause":pause}));
    }
    if q["action"] == "preview_delegations" {
        let mut result = json!({});
        for (request, keys, execution, ticket) in requests {
            let limits: Vec<_> = keys.iter().filter_map(|k| rules.get(k)).collect();
            result[&request] = json!({"rules":limits,"execution":execution,"ticket":ticket});
        }
        return Ok(result);
    }
    Ok(json!({"items":items}))
}
