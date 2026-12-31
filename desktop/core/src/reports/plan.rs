//! Explicit consent is independent of remembered folders. No live handles are persisted.
use crate::{Result, coordinator::local_data, saved, store::control};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::Path;
pub type Id = [u8; 16];
pub const DAY: i64 = 86400;
const KEY: [u8; 32] = *b"WuMode:patrol:authorization:v001";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: Id,
    /// Zero means history only.
    pub threshold: u32,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Volume {
    pub letter: char,
    pub limit: u32,
    pub delta: u32,
    pub rapid: u32,
}
#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub roots: Vec<Rule>,
    pub volumes: Vec<Volume>,
    pub alerts: bool,
    pub limit: u32,
    pub delta: u32,
    pub persistent: bool,
    pub since: i64,
    #[serde(default)]
    pub hour: u8,
    #[serde(default, rename = "workspace_recycle_v1")]
    pub recycle: bool,
}
impl Config {
    pub fn enabled(&self) -> bool {
        self.alerts || !self.roots.is_empty()
    }
    pub fn validate(&self) -> Result<()> {
        if !self.enabled()
            || self.roots.len() > saved::MAX_CHOICES
            || self.volumes.len() > 26
            || self.limit == 0
            || self.delta == 0
            || self.since < 0
            || self.hour > 23
            || self
                .roots
                .iter()
                .enumerate()
                .any(|(i, r)| self.roots[..i].iter().any(|x| x.id == r.id))
            || self.volumes.iter().enumerate().any(|(i, r)| {
                !r.letter.is_ascii_uppercase()
                    || r.limit == 0
                    || r.delta == 0
                    || r.rapid == 0
                    || self.volumes[..i].iter().any(|x| x.letter == r.letter)
            })
        {
            return Err("invalid patrol rules".into());
        }
        Ok(())
    }
}
/// Folder reads never populate Config, which also gates workspace automation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Observation {
    pub roots: Vec<Rule>,
    pub since: i64,
    pub expires: i64,
    pub days: u8,
    pub idle: u8,
}
impl Observation {
    pub fn valid_at(&self, t: i64) -> bool {
        self.since >= 0
            && self.since <= t
            && t < self.expires
            && (self.expires == 253402214400 || self.expires - self.since <= 90 * DAY)
            && matches!(self.days, 1 | 7)
            && matches!(self.idle, 5 | 15 | 30)
            && (1..=saved::MAX_CHOICES).contains(&self.roots.len())
            && self.roots.iter().enumerate().all(|(i, r)| {
                matches!(r.threshold, 0 | 1 | 5 | 10 | 20)
                    && !self.roots[..i].iter().any(|a| a.id == r.id)
            })
    }
}
const READ_KEY: [u8; 32] = *b"WuMode:patrol:observations:v0001";
pub fn observe(dir: &Path, plan: Option<&Observation>, t: i64) -> Result<()> {
    let mut c = store(dir)?;
    if let Some(p) = plan {
        if !p.valid_at(t) {
            return Err("invalid schedule".into());
        }
        for r in &p.roots {
            saved::saved_scope(dir, r.id)?;
        }
        let bytes = local_data(READ_KEY, &serde_json::to_vec(p)?, true)?;
        let tx = c.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO patrol_observation VALUES(1,?)",
            [bytes],
        )?;
        tx.execute("DELETE FROM patrol_consent WHERE slot=1", [])?;
        tx.commit()?;
    } else {
        c.execute("DELETE FROM patrol_observation", [])?;
    }
    Ok(())
}
pub fn observation(dir: &Path, t: i64) -> Result<Option<Observation>> {
    let Some(bytes) = store(dir)?
        .query_row(
            "SELECT sealed FROM patrol_observation WHERE slot=1",
            [],
            |r| r.get::<_, Vec<u8>>(0),
        )
        .optional()?
    else {
        return Ok(None);
    };
    let mut p: Observation = serde_json::from_slice(&local_data(READ_KEY, &bytes, false)?)?;
    if !p.valid_at(t) {
        return Ok(None);
    }
    let choices = saved::list(dir)?;
    p.roots
        .retain(|r| choices.iter().any(|c| c.id == r.id && c.label.is_some()));
    Ok((!p.roots.is_empty()).then_some(p))
}

/// The first complete inventory in this consent period is the fixed baseline.
pub fn observed_growth(
    dir: &Path,
    rule: &Rule,
    since: i64,
    scan: i64,
) -> Result<Option<super::Growth>> {
    if rule.threshold == 0 {
        return Ok(None);
    }
    let scope = saved::saved_scope(dir, rule.id)?;
    let c = store(dir)?;
    let pair=c.query_row("WITH valid AS (
      SELECT id,started,bytes,delta FROM scans JOIN baselines USING(id) JOIN scan_policy USING(id)
      WHERE status='complete' AND policy=3 AND scope=?1 AND started>=?2 AND errors=0 AND links=0 AND offline=0
    ) SELECT a.id,b.started-a.started,b.bytes-a.bytes FROM valid a JOIN valid b
      ON a.id<b.id AND b.id=?3 AND b.delta IS NOT NULL
      WHERE b.id>coalesce((SELECT through_id FROM patrol_ack WHERE root=?4),0)
      ORDER BY a.id LIMIT 1",params![scope,since,scan,rule.id],
      |r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?))).optional()?;
    Ok(pair.and_then(|(previous, elapsed, delta)| {
        (elapsed > 0 && delta >= i64::from(rule.threshold) * (1 << 30)).then_some(super::Growth {
            scan,
            previous,
            elapsed,
            bytes: delta as u64,
            level: 2,
        })
    }))
}

fn store(dir: &Path) -> Result<rusqlite::Connection> {
    let c = control(dir)?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS patrol_consent(slot INTEGER PRIMARY KEY CHECK(slot=1), sealed BLOB NOT NULL);
    CREATE TABLE IF NOT EXISTS patrol_observation(slot INTEGER PRIMARY KEY CHECK(slot=1), sealed BLOB NOT NULL);
    CREATE TABLE IF NOT EXISTS patrol_ack(root BLOB PRIMARY KEY, through_id INTEGER NOT NULL);")?;
    Ok(c)
}
pub fn persist(dir: &Path, config: Option<&Config>) -> Result<()> {
    let c = store(dir)?;
    if let Some(cfg) = config.filter(|c| c.persistent) {
        cfg.validate()?;
        let bytes = local_data(KEY, &serde_json::to_vec(cfg)?, true)?;
        c.execute("INSERT OR REPLACE INTO patrol_consent VALUES(1,?)", [bytes])?;
    } else {
        c.execute("DELETE FROM patrol_consent", [])?;
    }
    Ok(())
}
pub fn restore(dir: &Path) -> Result<Option<Config>> {
    let c = store(dir)?;
    let Some(bytes) = c
        .query_row(
            "SELECT sealed FROM patrol_consent WHERE slot=1 AND length(sealed)<=131072",
            [],
            |r| r.get::<_, Vec<u8>>(0),
        )
        .optional()?
    else {
        return Ok(None);
    };
    let plain = local_data(KEY, &bytes, false)?;
    let mut raw: serde_json::Value = serde_json::from_slice(&plain)?;
    let obj = raw.as_object_mut().ok_or("invalid patrol rules")?;
    let old = [
        "recycle",
        "recycle_verified",
        "recycle_local_merged",
        "worktrees",
    ];
    let migrate = old.iter().any(|key| obj.contains_key(*key));
    if migrate {
        let mut restricted = false;
        for key in old {
            if let Some(value) = obj.remove(key) {
                restricted |= if key == "worktrees" {
                    !value.as_array().ok_or("invalid policies")?.is_empty()
                } else {
                    value.as_bool().ok_or("invalid opt-in")?
                };
            }
        }
        if restricted {
            obj.insert("workspace_recycle_v1".to_owned(), false.into());
        }
    }
    let mut cfg: Config = serde_json::from_value(raw)?;
    cfg.validate()?;
    if !cfg.persistent {
        return Err("not persistent".into());
    }
    if migrate {
        let next = local_data(KEY, &serde_json::to_vec(&cfg)?, true)?;
        if c.execute(
            "UPDATE patrol_consent SET sealed=? WHERE slot=1 AND sealed=?",
            params![next, bytes],
        )? != 1
        {
            return Err("patrol changed".into());
        }
    }
    let had_roots = !cfg.roots.is_empty();
    let choices = saved::list(dir)?;
    cfg.roots
        .retain(|rule| choices.iter().any(|c| c.id == rule.id && c.label.is_some()));
    if had_roots && cfg.roots.is_empty() {
        return Ok(None);
    }
    Ok(cfg.enabled().then_some(cfg))
}
pub fn acknowledge(dir: &Path, roots: &[Id]) -> Result<()> {
    let mut c = store(dir)?;
    let tx = c.transaction()?;
    for id in roots {
        tx.execute(
            "INSERT OR REPLACE INTO patrol_ack SELECT ?1,coalesce(max(id),0) FROM scans",
            [id],
        )?;
    }
    tx.commit()?;
    Ok(())
}
/// A complete manual scan can satisfy the schedule, including after a restart.
/// Scheduling only. Growth comparisons still require complete scans.
pub fn last_inventory(dir: &Path, id: Id, now: i64) -> Result<Option<i64>> {
    let scope = saved::saved_scope(dir, id)?;
    Ok(control(dir)?.query_row(
        "SELECT max(started) FROM scans JOIN baselines USING(id) JOIN scan_policy USING(id)
        WHERE scope=? AND policy IN (3,4) AND status IN ('complete','partial') AND started<=?",
        params![scope, now],
        |r| r.get(0),
    )?)
}
pub fn trend(dir: &Path, id: Id, scan: i64) -> Result<Option<String>> {
    let scope = saved::saved_scope(dir, id)?;
    let c = store(dir)?;
    let ack: i64 = c.query_row(
        "SELECT coalesce((SELECT through_id FROM patrol_ack WHERE root=?),0)",
        [id],
        |r| r.get(0),
    )?;
    for (days, limit) in [(7, 50), (30, 100)] {
        let change:Option<i64>=c.query_row("WITH valid AS (SELECT id,bytes,started FROM scans JOIN baselines USING(id) JOIN scan_policy USING(id)
        WHERE status='complete' AND policy=3 AND errors=0 AND links=0 AND offline=0 AND scope=?1)
        SELECT b.bytes-a.bytes FROM valid a,valid b WHERE b.id=?2 AND a.id>=?3 AND b.started-a.started BETWEEN ?4 AND ?4+86400 ORDER BY a.started DESC LIMIT 1",
        params![scope,scan,ack,days*DAY],|r|r.get(0)).optional()?;
        if let Some(n) = change.filter(|n| *n > limit * (1i64 << 30)) {
            return Ok(Some(format!(
                "约 {days} 天增长 {:.1} GiB",
                n as f64 / 1073741824.
            )));
        }
    }
    Ok(None)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrate_patrol_once_without_new_deletion_rights() -> Result<()> {
        let d = tempfile::tempdir()?;
        let dir = d.path();
        let db = store(dir)?;
        for old in ["recycle", "recycle_verified", "recycle_local_merged"] {
            let mut raw = serde_json::json!({"alerts":true,"roots":[],"volumes":[],"since":10,"hour":1,"limit":5,"delta":5,"persistent":true,"worktrees":[]});
            raw[old] = true.into();
            let bytes = local_data(KEY, &serde_json::to_vec(&raw)?, true)?;
            db.execute("INSERT OR REPLACE INTO patrol_consent VALUES(1,?)", [bytes])?;
            assert!(!restore(dir)?.unwrap().recycle);
            let current = || {
                db.query_row("SELECT sealed FROM patrol_consent", [], |row| {
                    row.get::<_, Vec<u8>>(0)
                })
            };
            let converted = current()?;
            let _: Config = serde_json::from_slice(&local_data(KEY, &converted, false)?)?;
            assert!(!restore(dir)?.unwrap().recycle);
            assert_eq!(converted, current()?);
        }
        Ok(())
    }
    #[test]
    fn read_schedule_has_no_workspace_consent_and_expires() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = tempfile::tempdir()?;
        let dir = d.path();
        let id = saved::remember(dir, root.path())?;
        let mut p = Observation {
            roots: vec![Rule { id, threshold: 5 }],
            since: 10,
            expires: 10 + 30 * DAY,
            days: 7,
            idle: 5,
        };
        assert_eq!(observation(dir, 11)?, None);
        observe(dir, Some(&p), 11)?;
        assert_eq!(observation(dir, 11)?, Some(p.clone()));
        assert!(restore(dir)?.is_none());
        assert!(observation(dir, p.expires)?.is_none());
        p.roots.push(p.roots[0].clone());
        assert!(observe(dir, Some(&p), 12).is_err());
        observe(dir, None, 13)?;
        assert!(observation(dir, 14)?.is_none());
        Ok(())
    }
    #[test]
    fn consent_is_explicit_and_removal_cannot_reauthorize() -> Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path();
        let other = tempfile::tempdir()?;
        let id = saved::remember(p, other.path())?;
        let mut cfg = Config {
            roots: vec![Rule { id, threshold: 30 }],
            alerts: true,
            limit: 20,
            delta: 50,
            ..Default::default()
        };
        persist(p, Some(&cfg))?;
        assert!(restore(p)?.is_none());
        cfg.persistent = true;
        persist(p, Some(&cfg))?;
        assert_eq!(restore(p)?, Some(cfg.clone()));
        let scope = saved::saved_scope(p, id)?;
        let c = control(p)?;
        for (i, t, bytes) in [(1, 0, 1i64), (2, 7 * DAY, 60)] {
            c.execute(
                "INSERT INTO scans(id,status,started,bytes) VALUES(?,'complete',?,?)",
                params![i, t, bytes << 30],
            )?;
            c.execute("INSERT INTO scan_policy VALUES(?,3)", [i])?;
            c.execute(
                "INSERT INTO baselines(id,scope) VALUES(?,?)",
                params![i, scope],
            )?;
        }
        assert_eq!(last_inventory(p, id, 8 * DAY)?, Some(7 * DAY));
        assert!(trend(p, id, 2)?.is_some());
        let mut rule = Rule { id, threshold: 5 };
        c.execute("UPDATE baselines SET delta=? WHERE id=2", [59i64 << 30])?;
        assert_eq!(observed_growth(p, &rule, 0, 2)?.unwrap().bytes, 59u64 << 30);
        assert!(observed_growth(p, &rule, 1, 2)?.is_none());
        rule.threshold = 0;
        assert!(observed_growth(p, &rule, 0, 2)?.is_none());
        acknowledge(p, &[id])?;
        assert!(trend(p, id, 2)?.is_none());
        c.execute("UPDATE scans SET status='partial',errors=1 WHERE id=2", [])?;
        assert_eq!(last_inventory(p, id, 8 * DAY)?, Some(7 * DAY));
        c.execute("UPDATE scan_policy SET policy=4 WHERE id=2", [])?;
        assert_eq!(last_inventory(p, id, 8 * DAY)?, Some(7 * DAY));
        saved::forget(p, id)?;
        assert!(restore(p)?.is_none());
        persist(p, None)?;
        assert!(restore(p)?.is_none());
        Ok(())
    }
}
