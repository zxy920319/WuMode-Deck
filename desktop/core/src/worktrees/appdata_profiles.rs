//! Never retire a migrated database. Only the shell's disposable smoke profiles
//! can be selected, and only while they contain browser data alone.
use super::*;
use rusqlite::{
    Connection, OpenFlags,
    backup::{Backup, StepResult},
};
pub(super) fn smoke(path: &Path) -> bool {
    [names::PREVIEW_ID, names::LEGACY_PREVIEW_ID]
        .iter()
        .any(|id| {
            name(path)
                .strip_prefix(&format!("{id}.smoke-"))
                .is_some_and(|s| {
                    (1..=16).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_hexdigit())
                })
        })
}

pub(super) fn list(
    state: &Path,
    local: &Path,
    rows: &[Value],
    live: &impl Fn() -> bool,
) -> crate::Result<Vec<Value>> {
    let mut result = vec![];
    for dir in children(local) {
        let n = name(&dir);
        if !n.starts_with("app.witchup.desktop.") && !n.starts_with("app.wumode.desktop.") {
            continue;
        }
        if !live() {
            return Err("已暂停".into());
        }
        let (kind, reason) = if n == name(state) {
            ("当前在用", "当前 Deck 数据目录")
        } else if matches!(
            n,
            names::LEGACY_PREVIEW_ID
                | names::LEGACY_LOCALRC_ID
                | names::LEGACY_WORKTREE042_ID
                | names::LOCALRC_ID
                | names::PREVIEW_ID
                | names::WORKTREE042_ID
        ) {
            ("回退备用", "保留迁移来源与其他正式实例")
        } else if smoke(&dir) && rows.iter().any(|r| r["path"] == display(&dir)) {
            ("确认废弃", "仅有隔离测试的浏览器缓存或空目录")
        } else {
            ("无法判断", "未核实用途或含其他资料，保留")
        };
        let bytes = inspect_tree(&dir, live, true).ok().map(|v| v.bytes);
        result.push(json!({"path":display(&dir),"bytes":bytes,"kind":kind,"reason":reason}));
    }
    if !live() {
        return Err("已暂停".into());
    }
    Ok(result)
}

// Check the live control DB via a consistent SQLite snapshot. No backup file
// or raw database content is written to the workspace.
pub(super) fn verify(state: &Path) -> crate::Result<()> {
    let path = names::db_path(state);
    let _pins = crate::scan::local_directory(state)?;
    let db_file = file(&path, false)?;
    unique_id(&db_file)?;
    for ext in ["db-wal", "db-shm", "db-journal"] {
        let p = path.with_extension(ext);
        if p.try_exists()? {
            unique_id(&file(&p, false)?)?;
        }
    }
    let source = Connection::open_with_flags(display(&path), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut copy = Connection::open_in_memory()?;
    let backup = Backup::new(&source, &mut copy)?;
    if !matches!(backup.step(-1)?, StepResult::Done) {
        return Err("无法验证恢复副本".into());
    }
    drop(backup);
    let ok: String = copy.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    let count: i64 = copy.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE type='table'",
        [],
        |r| r.get(0),
    )?;
    if ok != "ok" || count == 0 || key(&path)? != identity(&db_file)? {
        return Err("无法验证恢复副本".into());
    }
    Ok(())
}
pub(super) fn collect(
    plan: &mut Plan,
    state: &Path,
    dir: &Path,
    commit: bool,
    live: &impl Fn() -> bool,
) -> crate::Result<()> {
    if !smoke(dir) || dir == state || checked_dir(state)?.parent() != dir.parent() {
        return Err("目录身份未知".into());
    }
    let inv = inventory(dir, live)?;
    for p in inv.dirs.iter().chain(&inv.files) {
        if p != dir && !p.starts_with(dir.join("EBWebView")) {
            return Err("测试目录含其他资料，保留".into());
        }
        if matches!(
            name(p).to_ascii_lowercase().as_str(),
            "wumode.db"
                | "witchup.db"
                | "inventory.db"
                | ".wumode"
                | ".witchup"
                | "backup"
                | "backups"
        ) || name(p).to_ascii_lowercase().ends_with(".bak")
        {
            return Err("测试目录含其他资料，保留".into());
        }
    }
    for d in inv.dirs {
        plan.pins.push(crate::scan::open(&d, true)?);
        plan.dirs.push((d.clone(), inv.ids[&d]));
    }
    for p in inv.files {
        if !live() || plan.bind_file(&p, commit, false, true)? != inv.ids[&p] {
            return Err("占用中或权限不足".into());
        }
    }
    plan.evidence = json!([inv.stamp, key(state)?, key(&names::db_path(state))?]);
    if commit {
        verify(state)?;
    }
    plan.detail = "仅移除隔离测试浏览器目录，清理前后验证当前库的恢复副本".into();
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn appdata_smoke_rechecks_state_and_preserves_rollback() -> crate::Result<()> {
        let tmp = tempfile::tempdir()?;
        let local = real(tmp.path())?;
        let state = local.join(names::PREVIEW_ID);
        let old = local.join(names::LEGACY_PREVIEW_ID);
        for dir in [&state, &old] {
            fs::create_dir(dir)?;
        }
        let keep = old.join("backup");
        fs::write(&keep, "keep")?;
        let dir = local.join("app.witchup.desktop.preview.smoke-1ab");
        let web = dir.join("EBWebView");
        fs::create_dir_all(&web)?;
        let extra = dir.join("inventory.db");
        let cache = web.join("Cache");
        fs::write(&cache, vec![2; 4096])?;
        let t = Target {
            kind: Type::Smoke,
            path: dir.clone(),
        };
        let run = |commit| prepare_in(&state, &local, &t, commit, &|| true);
        assert!(run(true).is_err());
        Connection::open(names::db_path(&state))?
            .execute_batch("CREATE TABLE sample(i);INSERT INTO sample VALUES(42)")?;
        let plain = PathBuf::from(display(&state));
        assert!(prepare_in(&plain, &local, &t, false, &|| true).is_ok());
        let row = run(false)?.row(&t);
        fs::write(&extra, "keep")?;
        assert!(run(true).is_err());
        fs::remove_file(extra)?;
        let f = File::open(&cache)?;
        assert!(run(true).is_err());
        drop(f);
        fs::write(&cache, vec![1; 8192])?;
        assert_ne!(run(true)?.row(&t), row);
        let rows = list(&state, &local, &[run(false)?.row(&t)], &|| true)?;
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().any(|r| r["kind"] == "确认废弃"));
        let plan = run(true)?;
        assert!(apply(&t, plan, &|| false).is_err());
        assert!(cache.exists());
        apply(&t, run(true)?, &|| true)?;
        verify(&state)?;
        assert!(!dir.exists());
        assert_eq!(fs::read_to_string(keep)?, "keep");
        Ok(())
    }
}
