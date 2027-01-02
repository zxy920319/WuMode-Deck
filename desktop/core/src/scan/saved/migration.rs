use super::*;

// Only rewrap the original authenticated record. Reconstructing it from the
// current path would silently authorize a replacement folder with the same name.
pub(super) fn migrate_choices(c: &mut Connection) -> Result<()> {
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if tx.table_exists(None, "choice_encoding_v2")? {
        tx.commit()?;
        return Ok(());
    }
    let rows = tx
        .prepare("SELECT id,sealed FROM scan_choices")?
        .query_map([], |r| {
            Ok((r.get::<_, [u8; 16]>(0)?, r.get::<_, Vec<u8>>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut complete = true;
    for (id, sealed) in rows {
        if decode(id, &sealed).is_ok() {
            continue;
        }
        let old = Sha256::new()
            .chain_update(b"witchup-scan-choice-v1")
            .chain_update(id)
            .finalize()
            .into();
        let Ok(plain) = local_data(old, &sealed, false) else {
            // A locked user profile or a damaged record must not lose data
            // or prevent recovery of other folders. Retry on a later open.
            complete = false;
            continue;
        };
        let next = local_data(entropy(id), &plain, true)?;
        if decode(id, &next).is_err() {
            complete = false;
            continue;
        }
        tx.execute(
            "UPDATE scan_choices SET sealed=? WHERE id=?",
            params![next, id],
        )?;
    }
    if complete {
        tx.execute_batch("CREATE TABLE choice_encoding_v2(slot INTEGER PRIMARY KEY)")?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reports::plan::{self, Config, Rule};

    #[test]
    fn rewrap_is_atomic_preserves_scope_and_does_not_restore_revocations() -> Result<()> {
        let d = tempfile::tempdir()?;
        let dir = d.path();
        let a = tempfile::tempdir()?;
        let b = tempfile::tempdir()?;
        let ids = remember_all(dir, &[a.path().to_owned(), b.path().to_owned()])?;
        let cfg = Config {
            roots: vec![Rule {
                id: ids[0],
                threshold: 5,
            }],
            persistent: true,
            limit: 1,
            delta: 1,
            recycle: true,
            ..Default::default()
        };
        plan::persist(dir, Some(&cfg))?;
        let c = db(dir)?;
        let scope = saved_scope(dir, ids[0])?;
        let consent = || {
            c.query_row("SELECT sealed FROM patrol_consent", [], |r| {
                r.get::<_, Vec<u8>>(0)
            })
        };
        let before = consent()?;
        c.execute_batch("DROP TABLE choice_encoding_v2")?;
        for id in &ids {
            let rec = read(&c, *id)?.0;
            let old = Sha256::new()
                .chain_update(b"witchup-scan-choice-v1")
                .chain_update(id)
                .finalize()
                .into();
            let blob = local_data(old, &serde_json::to_vec(&rec)?, true)?;
            c.execute(
                "UPDATE scan_choices SET sealed=? WHERE id=?",
                params![blob, id],
            )?;
        }
        c.execute_batch("CREATE TRIGGER stop_rewrap BEFORE UPDATE ON scan_choices WHEN OLD.rowid=2 BEGIN SELECT RAISE(ABORT,'interrupted'); END;")?;
        assert!(list(dir).is_err());
        assert!(read(&c, ids[0]).is_err());
        c.execute_batch("DROP TRIGGER stop_rewrap")?;
        let missing = b.path();
        let moved = b.path().with_extension("moved");
        std::fs::rename(missing, &moved)?;
        let result = (|| -> Result<()> {
            assert!(list(dir)?.iter().all(|v| v.label.is_some()));
            assert_eq!(saved_scope(dir, ids[0])?, scope);
            assert_eq!(consent()?, before);
            assert_eq!(plan::restore(dir)?, Some(cfg.clone()));
            assert!(authorize(dir, ids[1], false, |_| true).is_err());
            std::fs::create_dir(missing)?;
            assert!(authorize(dir, ids[1], false, |_| true).is_err());
            std::fs::remove_dir(missing)?;
            let once = read(&c, ids[0])?.1;
            crate::recover(dir)?;
            assert_eq!(read(&db(dir)?, ids[0])?.1, once);
            assert!(authorize(dir, ids[0], false, |_| true).is_ok());
            plan::persist(dir, None)?;
            crate::recover(dir)?;
            assert!(plan::restore(dir)?.is_none());
            Ok(())
        })();
        std::fs::remove_dir(moved)?;
        result
    }

    #[test]
    #[ignore = "requires a closed profile backup under the original Windows user"]
    fn verify_profile_copy() -> Result<()> {
        let source =
            PathBuf::from(std::env::var_os("DECK_TEST_PROFILE_BACKUP").ok_or("missing backup")?);
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        assert!(std::fs::metadata(source.join("wumode.db-wal")).map_or(true, |m| m.len() == 0));
        std::fs::copy(source.join("wumode.db"), dir.join("wumode.db"))?;
        let c = control(dir)?;
        let records = || -> Result<Vec<_>> {
            Ok(c.prepare("SELECT id,sealed FROM scan_choices ORDER BY id")?
                .query_map([], |r| {
                    Ok((r.get::<_, [u8; 16]>(0)?, r.get::<_, Vec<u8>>(1)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?)
        };
        let before = records()?;
        assert!(!before.is_empty());
        let permissions = || {
            c.query_row("SELECT sealed FROM patrol_consent WHERE slot=1", [], |r| {
                r.get::<_, Vec<u8>>(0)
            })
        };
        let original = permissions()?;
        let saved = list(dir)?;
        assert_eq!(saved.len(), before.len());
        assert!(saved.iter().all(|s| s.label.is_some()));
        let migrated = records()?;
        for ((id, old), (id2, new)) in before.iter().zip(&migrated) {
            assert_eq!(id, id2);
            let key = Sha256::new()
                .chain_update(b"witchup-scan-choice-v1")
                .chain_update(id)
                .finalize()
                .into();
            let plain =
                local_data(key, old, false).or_else(|_| local_data(entropy(*id), old, false))?;
            assert!(plain == local_data(entropy(*id), new, false)?);
        }
        assert!(original == permissions()?);
        let cfg = plan::restore(dir)?.ok_or("missing schedule")?;
        let available = cfg.roots.len();
        let again = plan::restore(dir)?;
        assert!(again == Some(cfg));
        assert!(migrated == records()?);
        assert!(original == permissions()?);
        if std::env::var_os("DECK_TEST_INCLUDE_INDEX").is_some() {
            assert!(
                std::fs::metadata(source.join("inventory.db-wal")).map_or(true, |m| m.len() == 0)
            );
            std::fs::copy(source.join("inventory.db"), dir.join("inventory.db"))?;
            let old = crate::history(dir)?;
            let expected: std::collections::BTreeMap<_, _> = c
                .prepare("SELECT drive,id FROM drive_heads")?
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let mut work = crate::recover_for_startup(dir)?;
            work.step()?;
            drop(work);
            crate::recover(dir)?;
            let idx = inventory(dir)?;
            let rows = crate::history(dir)?;
            let mut heads = std::collections::BTreeMap::new();
            let mut folders = 0;
            for row in rows.iter().filter(|s| s.available) {
                let mut folder = false;
                for label in &row.ranges {
                    let path = label.split_once(" · ").map_or(label.as_str(), |(_, p)| p);
                    if path.len() == 3 && path.ends_with(":\\") {
                        assert!(heads.insert(path.to_owned(), row.id).is_none());
                    } else {
                        folder = true;
                    }
                }
                folders += usize::from(folder);
                assert!(idx.query_row(
                    "SELECT count(*)=?2 AND sum(bytes)=?3 FROM entries WHERE run=?1",
                    params![row.id, row.files, row.bytes],
                    |r| r.get::<_, bool>(0)
                )?);
            }
            assert_eq!(heads, expected);
            assert_eq!(folders, 1);
            assert!(
                !idx.prepare(
                    "SELECT 1 FROM entries WHERE run NOT IN (SELECT run FROM checkpoint) LIMIT 1"
                )?
                .exists([])?
            );
            assert!(migrated == records()? && original == permissions()?);
            println!(
                "backup retention: {} -> {} snapshots, {} drive heads, {folders} folder scan",
                old.iter().filter(|s| s.available).count(),
                rows.iter().filter(|s| s.available).count(),
                heads.len()
            );
        }
        println!(
            "verified {} saved folders, {} linked patrol rules; payloads and IDs unchanged",
            saved.len(),
            available
        );
        Ok(())
    }
}
