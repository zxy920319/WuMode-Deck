//! Per Windows user, local to this Deck database. No project or account data.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;
const PANELS: [&str; 5] = ["journal", "decisions", "sessions", "pulls", "trees"];
#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    id: String,
    hidden: bool,
    wide: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Update {
    revision: i64,
    panels: Vec<Panel>,
}

fn normalize(input: Vec<Panel>) -> Vec<Panel> {
    let mut out = Vec::<Panel>::new();
    for p in input {
        if PANELS.contains(&p.id.as_str()) && !out.iter().any(|q| q.id == p.id) {
            out.push(p)
        }
    }
    for id in PANELS {
        if !out.iter().any(|q| q.id == id) {
            out.push(Panel {
                id: id.into(),
                hidden: false,
                wide: false,
            })
        }
    }
    out
}
pub fn access(dir: &Path, update: Option<Update>) -> crate::Result<Value> {
    let mut db = crate::store::control(dir)?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS overview_layout(id INTEGER PRIMARY KEY,rev INTEGER NOT NULL,panels TEXT NOT NULL); INSERT OR IGNORE INTO overview_layout VALUES(1,0,'[]');")?;
    let (mut rev, raw): (i64, String) = tx.query_row(
        "SELECT rev,panels FROM overview_layout WHERE id=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut panels = normalize(serde_json::from_str(&raw).unwrap_or_default());
    if let Some(u) = update {
        if u.panels != normalize(u.panels.clone()) {
            return Err("布局无效".into());
        }
        if panels != u.panels {
            if u.revision != rev {
                return Err("布局已更新，请重新打开工作区".into());
            }
            panels = u.panels;
            rev += 1;
            tx.execute(
                "UPDATE overview_layout SET rev=?1,panels=?2 WHERE id=1",
                rusqlite::params![rev, serde_json::to_string(&panels)?],
            )?;
        }
    }
    tx.commit()?;
    Ok(json!({"revision":rev,"panels":panels}))
}
#[test]
fn layout_restart_isolation_repair_and_conflict() -> crate::Result<()> {
    let a = tempfile::tempdir()?;
    let b = tempfile::tempdir()?;
    let before = access(a.path(), None)?;
    let mut next = before.clone();
    next["panels"][0]["hidden"] = true.into();
    next["panels"][2]["wide"] = true.into();
    next["panels"].as_array_mut().unwrap().swap(0, 2);
    let save = |v: &Value| access(a.path(), Some(serde_json::from_value(v.clone())?));
    let saved = save(&next)?;
    assert_eq!(saved, save(&next)?);
    assert_eq!(access(a.path(), None)?, saved);
    assert!(save(&before).is_err());
    assert_eq!(access(b.path(), None)?, before);
    next["panels"][0]["id"] = "not a widget".into();
    assert!(save(&next).is_err());
    crate::store::control(a.path())?.execute("UPDATE overview_layout SET panels='broken'", [])?;
    assert_eq!(access(a.path(), None)?["panels"], before["panels"]);
    Ok(())
}
