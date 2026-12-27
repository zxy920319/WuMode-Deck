use super::*;
use std::collections::{BTreeMap, BTreeSet};
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};
#[derive(Default)]
struct Bucket {
    input: u64,
    cached: u64,
    all: Vec<String>,
    comparable: Vec<String>,
}
impl Bucket {
    fn add(&mut self, row: &Value, valid: bool) -> Result<(), String> {
        let id = row["id"].as_str().ok_or(INVALID)?.to_string();
        self.all.push(id.clone());
        if valid
            && let (Some(input), Some(cached)) = (row["input"].as_u64(), row["cached"].as_u64())
            && cached <= input
        {
            self.input = self
                .input
                .checked_add(input)
                .filter(|n| *n < 1 << 53)
                .ok_or(INVALID)?;
            self.cached = self
                .cached
                .checked_add(cached)
                .filter(|n| *n < 1 << 53)
                .ok_or(INVALID)?;
            self.comparable.push(id);
        }
        Ok(())
    }
    fn result(self, key: &str) -> Value {
        let rate = (self.input > 0).then(|| 100.0 * self.cached as f64 / self.input as f64);
        json!({"date":key,"ids":self.all,"covered":self.comparable,"input":self.input,"cached":self.cached,"uncached":self.input-self.cached,"rate":rate})
    }
}

pub(super) fn query(s: &Value, q: &Value) -> Result<Value, String> {
    let offset = q["offset"]
        .as_i64()
        .filter(|n| (-720..=840).contains(n))
        .ok_or(INVALID)?;
    let zone = UtcOffset::from_whole_seconds(offset as i32 * 60).map_err(|_| INVALID)?;
    let week = match q["period"].as_str() {
        Some("week") => true,
        Some("day") => false,
        _ => return Err(INVALID.into()),
    };
    let model = q["model"].as_str().unwrap_or("");
    let mut groups = BTreeMap::<String, Bucket>::new();
    let mut seen = BTreeSet::new();
    let mut total = Bucket::default();
    let (mut missing, mut opening, mut unknown) = (0, 0, 0);
    for r in s["rows"].as_array().ok_or(INVALID)? {
        if (!model.is_empty() && r["model"] != model)
            || !seen.insert(r["id"].as_str().ok_or(INVALID)?)
        {
            continue;
        }
        let date = r["at"]
            .as_str()
            .and_then(|v| OffsetDateTime::parse(v, &Rfc3339).ok())
            .and_then(|v| v.checked_to_offset(zone))
            .map(|d| d.date());
        let key = if let Some(date) = date {
            if week {
                let (year, w, _) = date.to_iso_week_date();
                format!("{year}-W{w:02}")
            } else {
                date.to_string()
            }
        } else {
            missing += 1;
            String::new()
        };
        let reliable = matches!(r["usage_basis"].as_str(), Some("response" | "cumulative"));
        if r["usage_basis"] == "opening" {
            opening += 1
        } else if !reliable || !r["cached"].is_u64() || !r["input"].is_u64() {
            unknown += 1
        }
        let valid = reliable && date.is_some();
        groups.entry(key).or_default().add(r, valid)?;
        total.add(r, valid)?;
    }
    Ok(
        json!({"source":"Codex","session":s["session"],"version":s["version"],"offset":offset,"period":q["period"],"missingTime":missing,"opening":opening,"unknown":unknown,"summary":total.result(""),"groups":groups.into_iter().rev().map(|(k,b)|b.result(&k)).collect::<Vec<_>>()}),
    )
}
#[test]
fn cache_trend_weights_time_and_revocation() -> crate::Result<()> {
    let a = json!({"id":"a","input":100,"cached":80,"model":"A","usage_basis":"response","at":"2026-03-22T23:59:00Z"});
    let mut b = a.clone();
    b["id"] = "b".into();
    b["input"] = 900.into();
    b["cached"] = 0.into();
    b["model"] = "B".into();
    b["at"] = "2026-03-23T00:01:00Z".into();
    let mut c = b.clone();
    c["id"] = "c".into();
    c["cached"] = Value::Null;
    let s = json!({"rows":[a,b,c,a]});
    let mut q = json!({"offset":0,"period":"week"});
    let result = query(&s, &q)?;
    assert_eq!(result["groups"].as_array().unwrap().len(), 2);
    assert_eq!(result["summary"]["covered"], json!(["a", "b"]));
    assert_eq!(result["summary"]["rate"], 8.0);
    q["period"] = "day".into();
    q["offset"] = 60.into();
    assert_eq!(query(&s, &q)?["groups"].as_array().unwrap().len(), 1);
    q["model"] = "A".into();
    assert_eq!(query(&s, &q)?["summary"]["rate"], 80.0);
    for field in ["at", "usage_basis", "input", "cached"] {
        let mut partial = a.clone();
        partial[field] = Value::Null;
        assert!(query(&json!({"rows":[partial]}), &q)?["summary"]["rate"].is_null());
    }
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let path = dir.join("sample.jsonl");
    tests::fixture(&path, "demo")?;
    let v = execute(dir, &json!({"action":"import"}), Some(&path))?;
    let mut read = json!({"action":"cache_trend","session":v["session"],"version":v["version"],"period":"day","offset":0});
    assert_eq!(execute(dir, &read, None)?["summary"]["rate"], 80.0);
    let v = execute(dir, &json!({"action":"rebuild"}), Some(&path))?;
    read["version"] = v["version"].clone();
    assert_eq!(execute(dir, &read, None)?["summary"]["input"], 300);
    execute(
        dir,
        &json!({"action":"forget","session":v["session"],"version":v["version"]}),
        None,
    )?;
    assert!(execute(dir, &read, None).is_err());
    Ok(())
}
