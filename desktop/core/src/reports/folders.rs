use crate::{Result, saved, store::control};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
pub struct FolderTrend {
    id: [u8; 16],
    verified: bool,
    readings: Vec<Reading>,
    change: Option<i64>,
}
#[derive(Serialize)]
struct Reading {
    scan: i64,
    started: i64,
    bytes: Option<i64>,
}

fn history(dir: &Path, id: [u8; 16]) -> Result<FolderTrend> {
    let scope = saved::saved_scope(dir, id)?;
    let conn = control(dir)?;
    // Preserve gaps rather than treating partial scans as empty directories.
    let mut query = conn.prepare(
        "WITH samples AS (
        SELECT id,started,delta,
        CASE WHEN status='complete' AND errors=0 AND offline=0 AND links=0 THEN bytes END AS valid
        FROM scans JOIN baselines USING(id) JOIN scan_policy USING(id) WHERE scope=?1 AND policy=3
      )
      SELECT id,started,valid,delta,
        (SELECT valid FROM samples WHERE valid IS NOT NULL ORDER BY id LIMIT 1)
      FROM samples ORDER BY id DESC LIMIT 12",
    )?;
    let mut change = None;
    let mut readings = Vec::new();
    let mut rows = query.query([&scope])?;
    while let Some(row) = rows.next()? {
        let bytes: Option<i64> = row.get(2)?;
        if readings.is_empty() && row.get::<_, Option<i64>>(3)?.is_some() {
            change = bytes
                .zip(row.get::<_, Option<i64>>(4)?)
                .map(|(last, first)| last - first);
        }
        readings.push(Reading {
            scan: row.get(0)?,
            started: row.get(1)?,
            bytes,
        });
    }
    let verified = saved::authorize(dir, id, false, |_| true).is_ok();
    Ok(FolderTrend {
        id,
        verified,
        readings,
        change: change.filter(|_| verified),
    })
}

pub fn folders(dir: &Path, active: impl Fn() -> bool) -> Result<Vec<FolderTrend>> {
    let mut rows = Vec::new();
    for choice in saved::list(dir)? {
        if !active() {
            return Err("inactive".into());
        }
        let id = choice.id;
        rows.push(history(dir, id).unwrap_or(FolderTrend {
            id,
            verified: false,
            readings: vec![],
            change: None,
        }));
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_excludes_other_disks_and_drops_change_on_partial_or_missing_root() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = tempfile::tempdir()?;
        let dir = d.path();
        let id = saved::remember(dir, root.path())?;
        let scope = saved::saved_scope(dir, id)?;
        let c = control(dir)?;
        for (i, n) in [(1, 100), (2, 150), (3, 0)] {
            c.execute(
                "INSERT INTO scans(id,status,started,bytes) VALUES(?1,'complete',?1,?2)",
                [i, n],
            )?;
            c.execute("INSERT INTO scan_policy VALUES(?,3)", [i])?;
            let key = if i == 3 {
                vec![42u8; 32]
            } else {
                scope.clone()
            };
            c.execute(
                "INSERT INTO baselines(id,scope,delta) VALUES(?,?,?)",
                rusqlite::params![i, key, n - 100],
            )?;
        }
        let row = history(dir, id)?;
        assert_eq!(row.change, Some(50));
        assert_eq!(row.readings.len(), 2);
        c.execute("UPDATE scans SET status='partial',offline=1 WHERE id=2", [])?;
        let row = history(dir, id)?;
        assert!(row.change.is_none());
        assert!(row.readings[0].bytes.is_none());
        c.execute(
            "UPDATE scans SET status='complete',offline=0 WHERE id=2",
            [],
        )?;
        drop(root);
        let row = history(dir, id)?;
        assert!(!row.verified);
        assert!(row.change.is_none());
        assert_eq!(row.readings[0].bytes, Some(150));
        Ok(())
    }
}
