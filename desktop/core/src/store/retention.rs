use super::*;
use rusqlite::{Transaction, TransactionBehavior::Immediate};
use std::collections::BTreeSet;

// A scan can contain multiple drives and extra directories. Retire *parts*,
// not just runs: a later C: scan must neither lose D: nor keep the old C:.
pub(crate) fn retire_inventory(dir: &Path) -> Result<InventoryCleanup> {
    let mut idx = inventory(dir)?;
    let mut c = control(dir)?;
    let tx = idx.transaction_with_behavior(Immediate)?;
    apply_slices(&tx, &mut c)?;
    let rows = history(dir)?;
    // The scan worker commits the inventory before publishing its control
    // record. Never collect another writer's in-flight checkpoint.
    if c.query_row(
        "SELECT EXISTS(SELECT 1 FROM scans WHERE status IN ('pending','running'))",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        return Err("scan in progress".into());
    }
    tx.execute_batch("CREATE TEMP TABLE keep(id INTEGER PRIMARY KEY)")?;
    let mut drives_seen = BTreeSet::new();
    let mut folder_seen = false;
    let mut keep = Vec::new();
    for row in rows
        .iter()
        .filter(|s| s.available && matches!(s.status.as_str(), "complete" | "partial"))
    {
        let mut kept = Vec::new();
        let mut removed = Vec::new();
        let mut has_folders = false;
        for item in &row.ranges {
            let retain = if let Some(letter) = drives::drive(item) {
                drives_seen.insert(letter)
            } else {
                has_folders = true;
                !folder_seen
            };
            if retain {
                kept.push(item.clone());
            } else {
                removed.push(item);
            }
        }
        // Unreadable DPAPI labels cannot safely be classified as folders.
        // Leave the original intact until the user's profile can read it.
        if row.ranges.is_empty() {
            if c.query_row(
                "SELECT EXISTS(SELECT 1 FROM scan_ranges WHERE id=?)",
                [row.id],
                |r| r.get::<_, bool>(0),
            )? {
                tx.execute("INSERT INTO keep VALUES(?)", [row.id])?;
                continue;
            }
            if folder_seen {
                continue;
            }
            has_folders = true;
        } else if kept.is_empty() {
            continue;
        }
        folder_seen |= has_folders;
        if !removed.is_empty() {
            trim_parts(&tx, &c, row, &kept, &removed)?;
        }
        keep.push((row.id, kept));
        tx.execute("INSERT INTO keep VALUES(?)", [row.id])?;
    }
    let runs = retire_runs(&tx)?;
    tx.commit()?;

    // Cleanup is restartable. A crash here leaves the new inventory and its
    // sealed hand-off together; replay it before classifying any runs.
    let tx = idx.transaction_with_behavior(Immediate)?;
    apply_slices(&tx, &mut c)?;
    let ctl = c.transaction_with_behavior(Immediate)?;
    for (id, ranges) in keep {
        remember_drives(&ctl, id, &ranges)?;
    }
    // Keep only small samples needed for per-folder schedules and trends.
    // Drop expired paths, duplicate grants and cached per-run details.
    let expired = ctl
        .prepare(
            "SELECT id FROM scan_ranges JOIN scans USING(id)
         WHERE status NOT IN ('pending','running') AND id<=?",
        )?
        .query_map([rows.first().map_or(0, |s| s.id)], |r| r.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in expired {
        if tx
            .prepare_cached("SELECT 1 FROM checkpoint WHERE run=?")?
            .exists([id])?
        {
            continue;
        }
        ctl.execute("DELETE FROM scan_ranges WHERE id=?", [id])?;
        ctl.execute("DELETE FROM drive_heads WHERE id=?", [id])?;
        ctl.execute("DELETE FROM duplicate_roots WHERE id=?", [id])?;
        ctl.execute("DELETE FROM scan_reuse WHERE id=?", [id])?;
        ctl.execute("DELETE FROM scan_content_check WHERE id=?", [id])?;
        ctl.execute("DELETE FROM same_size_deltas WHERE id=?", [id])?;
    }
    ctl.commit()?;
    tx.commit()?;
    if !runs.is_empty() {
        idx.execute_batch("PRAGMA cache_size=-32768; PRAGMA wal_autocheckpoint=8192;")?;
    }
    Ok(InventoryCleanup { db: idx, runs })
}

// Checkpoint invalidation also clears derived caches. Preserve discovery
// markers for surviving roots, including empty directories with no entries.
fn trim_parts(
    tx: &Transaction<'_>,
    c: &Connection,
    row: &Summary,
    kept: &[String],
    removed: &[&String],
) -> Result<()> {
    let id = row.id;
    let original: Vec<u8> =
        c.query_row("SELECT sealed FROM scan_ranges WHERE id=?", [id], |r| {
            r.get(0)
        })?;
    let remaining =
        crate::coordinator::local_data(range_key(id), &serde_json::to_vec(kept)?, true)?;
    tx.execute_batch("CREATE TEMP TABLE IF NOT EXISTS retained_markers AS SELECT * FROM discovery_markers WHERE 0;
        DELETE FROM retained_markers;")?;
    for item in kept {
        let (key, _) = drives::split_range(item);
        if key.is_empty() {
            return Err("invalid retained range".into());
        }
        tx.execute(
            "INSERT INTO retained_markers SELECT * FROM discovery_markers
            WHERE run=? AND (parent=? OR (parent>=? AND parent<?))",
            params![id, key, format!("{key}\\"), format!("{key}]")],
        )?;
    }
    if tx.execute(
        "DELETE FROM checkpoint WHERE run=? AND files=? AND bytes=?",
        params![id, row.files, row.bytes],
    )? != 1
    {
        return Err("changed scan".into());
    }
    for item in removed {
        let (key, _) = drives::split_range(item);
        if key.is_empty() {
            return Err("invalid expired range".into());
        }
        tx.execute(
            "DELETE FROM entries WHERE run=? AND path>=? AND path<?",
            params![id, format!("{key}\\"), format!("{key}]")],
        )?;
    }
    tx.execute(
        "INSERT INTO discovery_markers SELECT * FROM retained_markers",
        [],
    )?;
    tx.execute("INSERT INTO checkpoint SELECT ?1,count(*),coalesce(sum(bytes),0) FROM entries WHERE run=?1",[id])?;
    tx.execute(
        "INSERT INTO pending_slice VALUES(?,?,?)",
        params![id, original, remaining],
    )?;
    Ok(())
}

// The two WAL databases cannot commit atomically. Only apply a hand-off to
// its exact source, and accept a second replay after a control commit.
fn apply_slices(tx: &Transaction<'_>, c: &mut Connection) -> Result<()> {
    if !tx.prepare("SELECT 1 FROM pending_slice")?.exists([])? {
        return Ok(());
    }
    let ctl = c.transaction_with_behavior(Immediate)?;
    let mut q = tx.prepare(
        "SELECT run,original,remaining,files,bytes FROM pending_slice JOIN checkpoint USING(run)",
    )?;
    let mut changes = q.query([])?;
    while let Some(row) = changes.next()? {
        let id: i64 = row.get(0)?;
        let original: Vec<u8> = row.get(1)?;
        let new: Vec<u8> = row.get(2)?;
        if ctl.execute(
            "UPDATE scan_ranges SET sealed=?1 WHERE id=?2 AND sealed IN (?1,?3)",
            params![new, id, original],
        )? != 1
        {
            return Err("changed source ranges".into());
        }
        ctl.execute(
            "UPDATE scans SET files=?,bytes=?,allocated=NULL WHERE id=?",
            params![row.get::<_, i64>(3)?, row.get::<_, i64>(4)?, id],
        )?;
        // Never use a subset for a comparison or authorize it as the original.
        ctl.execute("DELETE FROM baselines WHERE id=?", [id])?;
        ctl.execute("DELETE FROM same_size_deltas WHERE id=?", [id])?;
        ctl.execute("DELETE FROM duplicate_roots WHERE id=?", [id])?;
        ctl.execute("DELETE FROM skill_totals WHERE run=?", [id])?;
        ctl.execute("DELETE FROM scan_reuse WHERE id=?", [id])?;
    }
    ctl.commit()?;
    tx.execute("DELETE FROM pending_slice", [])?;
    Ok(())
}

#[test]
fn mixed_roots_survive_interruption_between_the_two_databases() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let c = control(dir)?;
    let db = inventory(dir)?;
    let add = |id: i64, ranges: Vec<&str>, paths: Vec<&str>| -> Result<()> {
        let sealed =
            crate::coordinator::local_data(range_key(id), &serde_json::to_vec(&ranges)?, true)?;
        c.execute(
            "INSERT INTO scans(id,status,files,bytes) VALUES(?1,'complete',?2,?2)",
            params![id, paths.len()],
        )?;
        c.execute("INSERT INTO scan_ranges VALUES(?,?)", params![id, sealed])?;
        for path in &paths {
            db.execute(
                "INSERT INTO entries(run,path,bytes) VALUES(?,?,1)",
                params![id, path],
            )?;
        }
        db.execute(
            "INSERT INTO checkpoint VALUES(?1,?2,?2)",
            params![id, paths.len()],
        )?;
        Ok(())
    };
    add(
        1,
        vec![r"C盘-1 · C:\", r"D盘-2 · D:\", r"F盘-3 · F:\work"],
        vec![r"C盘-1\old", r"D盘-2\kept", r"F盘-3\old"],
    )?;
    add(2, vec![r"C:\"], vec!["new"])?;
    add(3, vec![r"F:\data"], vec!["latest"])?;
    db.execute_batch(
        r"INSERT INTO discovery_markers VALUES(1,'D盘-2\code','a','test'),(1,'C盘-1','b','test');",
    )?;
    c.execute_batch("CREATE TRIGGER stop_slice BEFORE UPDATE ON scan_ranges BEGIN SELECT RAISE(ABORT,'interruption');END;")?;
    assert!(recover(dir).is_err());
    c.execute_batch("DROP TRIGGER stop_slice;")?;
    for _ in 0..2 {
        recover(dir)?;
        let rows = history(dir)?;
        assert!(rows.iter().map(|s| s.id).eq([3, 2, 1]));
        assert_eq!(rows[2].ranges, [r"D盘-2 · D:\"]);
        assert_eq!((rows[2].files, rows[2].bytes), (1, 1));
        assert_eq!(
            db.query_row("SELECT count(*) FROM entries", [], |r| r.get::<_, i64>(0))?,
            3
        );
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM entries WHERE path LIKE '%old'",
                [],
                |r| r.get::<_, i64>(0)
            )?,
            0
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM discovery_markers", [], |r| r
                .get::<_, i64>(0))?,
            1
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM pending_slice", [], |r| r
                .get::<_, i64>(0))?,
            0
        );
    }
    add(4, vec![r"D:\"], vec!["replacement"])?;
    recover(dir)?;
    assert!(history(dir)?.iter().map(|s| s.id).eq([4, 3, 2]));
    assert_eq!(combined(dir, &history(dir)?)?.unwrap().files, 2);
    Ok(())
}
