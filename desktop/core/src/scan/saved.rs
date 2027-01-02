//! Remember a selection, never an authorization. No path is touched on list.
use super::*;
pub mod disks;
mod migration;

/// Bound local storage and native confirmations independently of worker batches.
pub const MAX_CHOICES: usize = 512;
use crate::coordinator::local_data;
use rusqlite::Connection;

#[derive(serde::Serialize)]
pub struct Choice {
    pub id: [u8; 16],
    pub label: Option<String>,
    pub category: Option<String>,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Record {
    path: PathBuf,
    scope: Vec<u8>,
    #[serde(default)]
    category: Option<String>,
}
pub(super) fn db(dir: &Path) -> Result<Connection> {
    let mut c = control(dir)?;
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS scan_choices(
        id BLOB PRIMARY KEY NOT NULL CHECK(length(id)=16),
        sealed BLOB NOT NULL CHECK(length(sealed) BETWEEN 1 AND 131072))",
    )?;
    if !c.table_exists(None, "choice_encoding_v2")? {
        migration::migrate_choices(&mut c)?;
    }
    Ok(c)
}

fn entropy(id: [u8; 16]) -> [u8; 32] {
    Sha256::new()
        .chain_update(b"wumode-scan-choice-v1")
        .chain_update(id)
        .finalize()
        .into()
}
fn decode(id: [u8; 16], bytes: &[u8]) -> Result<Record> {
    let item: Record = serde_json::from_slice(&local_data(entropy(id), bytes, false)?)?;
    if item.scope.len() != 32 || !item.path.is_absolute() {
        return Err("invalid choice".into());
    }
    label(&item.path)?;
    Ok(item)
}
pub(super) fn label(path: &Path) -> Result<String> {
    let s = path.to_str().ok_or("unsupported path")?;
    if s.chars()
        .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        || s.encode_utf16().count() > 1400
    {
        return Err("ambiguous path".into());
    }
    Ok(s.strip_prefix(r"\\?\").unwrap_or(s).to_owned())
}
fn choices<T>(db: &Connection, map: impl Fn([u8; 16], Option<Record>) -> T) -> Result<Vec<T>> {
    let mut q = db.prepare("SELECT id,sealed FROM scan_choices ORDER BY rowid LIMIT ?")?;
    let choices = q
        .query_map([MAX_CHOICES + 1], |row| {
            let id = row.get(0)?;
            let sealed: Vec<u8> = row.get(1)?;
            Ok(map(id, decode(id, &sealed).ok()))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if choices.len() > MAX_CHOICES {
        return Err("too many choices".into());
    }
    Ok(choices)
}
fn rows(db: &Connection) -> Result<Vec<Choice>> {
    choices(db, |id, item| Choice {
        id,
        label: item.as_ref().and_then(|r| label(&r.path).ok()),
        category: item.and_then(|r| r.category),
    })
}

/// A location hint for a native confirmation. Do not visit any saved directory.
pub(super) fn matching_path(db: &Connection, scope: &[u8]) -> Option<PathBuf> {
    let mut matches = choices(db, |_, item| {
        item.filter(|r| r.scope == scope).map(|r| r.path)
    })
    .ok()?
    .into_iter()
    .flatten();
    let path = matches.next()?;
    matches.next().is_none().then_some(path)
}

pub fn list(dir: &Path) -> Result<Vec<Choice>> {
    rows(&db(dir)?)
}

/// Called only after the native picker and a separate save confirmation.
/// Review local paths only. No registration, grants or scans are persisted here.
pub fn review_paths(dir: &Path, paths: &[PathBuf]) -> Result<(Vec<PathBuf>, Vec<String>)> {
    let existing = list(dir)?.into_iter().filter_map(|r| r.label)
        .map(|s| (PathBuf::from(s.to_lowercase()), s)).collect::<Vec<_>>();
    let mut notes = Vec::new();
    let mut accepted = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();
    // Prefer a narrower path on overlap. A parent needs its own explicit selection.
    let mut paths = paths.iter().collect::<Vec<_>>();
    paths.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    for path in paths {
        let Ok(grant) = skill_roots::grant(dir, path, false) else {
            notes.push(format!("不可用，跳过 · {}", label(path)?));
            continue;
        };
        let name = label(&grant.root)?;
        let key = PathBuf::from(name.to_lowercase());
        if existing.iter().any(|(old,_)| old == &key) || seen.contains(&key) {
            notes.push(format!("重复，跳过 · {name}"));
        } else if seen.iter().any(|child| child.starts_with(&key)) {
            notes.push(format!("与子目录重叠，保留较小范围 · {name}"));
        } else {
            for (old, display) in &existing {
                if old.starts_with(&key) {
                    notes.push(format!("包含已保存子目录 · {display}。原巡检保留，移除子目录登记才会停止其巡检。"));
                } else if key.starts_with(old) {
                    notes.push(format!("上级目录已保存 · {display}"));
                }
            }
            seen.push(key);
            accepted.push(path.clone());
        }
    }
    Ok((accepted, notes))
}

pub fn remember(dir: &Path, chosen: &Path) -> Result<[u8; 16]> {
    remember_all(dir, &[chosen.to_owned()]).map(|ids| ids[0])
}

/// One transaction, no restored grants or patrol permissions.
pub fn remember_all(dir: &Path, paths: &[PathBuf]) -> Result<Vec<[u8; 16]>> {
    remember_typed(dir, paths, &[])
}

pub fn remember_typed(dir: &Path, paths: &[PathBuf], categories: &[&str]) -> Result<Vec<[u8; 16]>> {
    if !categories.is_empty() && categories.len() != paths.len() {
        return Err("invalid categories".into());
    }
    if paths.is_empty() || paths.len() > MAX_CHOICES {
        return Err("selection limit".into());
    }
    let mut conn = db(dir)?;
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut ids = Vec::new();
    let mut existing = rows(&tx)?;
    for (i, path) in paths.iter().enumerate() {
        ids.push(insert_choice(
            dir,
            path,
            &tx,
            &mut existing,
            categories.get(i).copied(),
        )?);
    }
    tx.commit()?;
    Ok(ids)
}
fn insert_choice(
    dir: &Path,
    chosen: &Path,
    tx: &Connection,
    existing: &mut Vec<Choice>,
    category: Option<&str>,
) -> Result<[u8; 16]> {
    let grant = skill_roots::grant(dir, chosen, false)?;
    let display = label(&grant.root)?;
    let record = Record {
        path: grant.root.clone(),
        scope: grant.scope()?,
        category: match std::fs::symlink_metadata(grant.root.join(".git")) {
            _ if chosen
                .file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("skills")) =>
            {
                Some("Skills 目录".into())
            }
            Ok(m) if m.is_dir() => Some("Git 仓库".into()),
            Ok(m) if m.is_file() => Some("Git 工作树或子模块".into()),
            _ => category.filter(|s| !s.is_empty()).map(str::to_owned),
        },
    };
    if let Some(old) = existing.iter().find(|r| {
        r.label
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case(&display))
    }) {
        if read(tx, old.id)?.0.scope != record.scope {
            return Err("replaced choice".into());
        }
        return Ok(old.id);
    }
    if existing.len() >= MAX_CHOICES {
        return Err("selection limit".into());
    }
    let id: [u8; 16] = tx.query_row("SELECT randomblob(16)", [], |r| r.get(0))?;
    let sealed = local_data(entropy(id), &serde_json::to_vec(&record)?, true)?;
    grant.check_root()?;
    tx.execute(
        "INSERT INTO scan_choices(id,sealed) VALUES(?,?)",
        params![id, sealed],
    )?;
    existing.push(Choice {
        id,
        label: Some(display),
        category: record.category,
    });
    Ok(id)
}

fn read(conn: &Connection, id: [u8; 16]) -> Result<(Record, Vec<u8>)> {
    let bytes: Vec<u8> =
        conn.query_row("SELECT sealed FROM scan_choices WHERE id=?", [id], |r| {
            r.get(0)
        })?;
    Ok((decode(id, &bytes)?, bytes))
}
pub(super) fn registration(conn: &Connection,id:[u8;16])->Result<(String,[u8;16])>{
    let record=read(conn,id)?.0;
    Ok((label(&record.path)?,record.scope.get(..16).ok_or("invalid scope")?.try_into()?))
}
pub(crate) fn saved_scope(dir: &Path, id: [u8; 16]) -> Result<Vec<u8>> {
    Ok(read(&db(dir)?, id)?.0.scope)
}

/// A remembered directory grants no access by itself.
pub fn path(dir: &Path, id: [u8; 16]) -> Result<PathBuf> {
    Ok(read(&db(dir)?, id)?.0.path)
}

pub fn forget(dir: &Path, id: [u8; 16]) -> Result<()> {
    forget_records(dir, &[id], false)
}

pub fn missing_folder(path: &Path) -> bool {
    // An absent drive, denied access or a replaced root is not a deleted folder.
    std::fs::symlink_metadata(path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        && path.parent().is_some_and(|parent| parent.is_dir())
}

pub fn forget_missing(dir: &Path, ids: &[[u8; 16]]) -> Result<()> {
    forget_records(dir, ids, true)
}

fn forget_records(dir: &Path, ids: &[[u8; 16]], only_missing: bool) -> Result<()> {
    if !(1..=MAX_CHOICES).contains(&ids.len()) {
        return Err("invalid selection".into());
    }
    let mut conn = db(dir)?;
    let tx = conn.transaction()?;
    for &id in ids {
        if only_missing && !missing_folder(&read(&tx, id)?.0.path) {
            return Err("folder state changed".into());
        }
        if tx.execute("DELETE FROM scan_choices WHERE id=?", [id])? != 1 {
            return Err("unknown choice".into());
        }
    }
    tx.commit()?;
    Ok(())
}
pub fn authorize(
    dir: &Path,
    id: [u8; 16],
    hash: bool,
    confirm: impl FnOnce(&str) -> bool,
) -> Result<Grant> {
    let conn = db(dir)?;
    let (item, sealed) = read(&conn, id)?;
    if !confirm(&label(&item.path)?) {
        return Err("not confirmed".into());
    }
    let current = || -> Result<bool> {
        Ok(conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM scan_choices WHERE id=? AND sealed=?)",
            params![id, sealed],
            |row| row.get(0),
        )?)
    };
    if !current()? {
        return Err("removed choice".into());
    }
    let grant = skill_roots::grant(dir, &item.path, hash)?;
    if grant.root != item.path || grant.scope()? != item.scope || !current()? {
        grant.revoke();
        return Err("root changed".into());
    }
    Ok(grant)
}

/// Confirm each stored identity before starting any work. No implicit
/// authorization for descendants, duplicates or unavailable choices.
pub fn batch(
    dir: &Path,
    ids: &[[u8; 16]],
    hash: bool,
    confirm: impl FnMut(&str) -> bool,
) -> Result<Vec<Grant>> {
    check_batch(dir, ids, hash, confirm, None)
}

/// For a single combined confirmation, collect every unavailable label.
/// Never return partial grants or continue past an interactive refusal.
pub fn preview_batch(
    dir: &Path,
    ids: &[[u8; 16]],
    hash: bool,
    names: &mut Vec<String>,
    failed: &mut Vec<String>,
) -> Result<Vec<Grant>> {
    check_batch(dir, ids, hash, |name| {
        names.push(name.to_owned());
        true
    }, Some(failed))
}

fn check_batch(
    dir: &Path,
    ids: &[[u8; 16]],
    hash: bool,
    mut confirm: impl FnMut(&str) -> bool,
    mut failed: Option<&mut Vec<String>>,
) -> Result<Vec<Grant>> {
    if !(1..=MAX_CHOICES).contains(&ids.len())
        || ids.iter().enumerate().any(|(i, id)| ids[..i].contains(id))
    {
        return Err("invalid selection".into());
    }
    let mut selected: Vec<Grant> = Vec::new();
    for &id in ids {
        let mut name = None;
        let grant = match authorize(dir, id, hash, |label| {
            if failed.is_some() {
                name = Some(label.to_owned());
            }
            confirm(label)
        }) {
            Ok(grant) => grant,
            Err(err) => match (failed.as_deref_mut(), name) {
                (Some(paths), Some(path)) => {
                    paths.push(path);
                    continue;
                }
                _ => return Err(err),
            },
        };
        if selected
            .iter()
            .any(|g| g.root.starts_with(&grant.root) || grant.root.starts_with(&g.root))
        {
            return Err("overlapping roots".into());
        }
        selected.push(grant);
    }
    if selected.len() != ids.len() {
        return Err("unavailable roots".into());
    }
    let choices = list(dir)?;
    for (id, g) in ids.iter().zip(&selected) {
        g.check_root()?;
        if !choices.iter().any(|c| c.id == *id && c.label.is_some()) {
            return Err("removed choice".into());
        }
    }
    Ok(selected)
}

/// Read-only model listings for the current batch. This capability is never
/// serialized and has no path or action handle that can be supplied by a caller.
#[derive(Clone)]
pub struct ModelList {
    run: i64,
    scope: Vec<u8>,
    models: Arc<[ModelRow]>,
}
#[derive(Clone, serde::Serialize)]
pub struct ModelRow {
    pub path: String,
    pub bytes: u64,
    pub precision: Option<String>,
}
impl ModelList {
    pub fn capture(dir: &Path, grant: &Grant, summary: &Summary) -> Result<Self> {
        grant.check_root()?;
        let scope = grant.scope()?;
        if !control(dir)?.query_row("SELECT EXISTS(SELECT 1 FROM scans JOIN baselines USING(id) JOIN scan_policy USING(id) WHERE id=? AND scope=? AND policy=3 AND status IN ('complete','partial') AND files=? AND bytes=?)",params![summary.id,scope,summary.files,summary.bytes],|r|r.get::<_,bool>(0))?{
           return Err("unavailable inventory".into())
        }
        // A later folder in this batch replaces the on-disk snapshot. Keep
        // only the read-only model rows for the lifetime of the batch.
        let models = crate::store::snapshot(dir, summary.id, true, |tx| {
            let mut query=tx.prepare("SELECT path,bytes,category FROM entries WHERE run=? AND category IN ('model','model_partial','model_disabled','model_blob') ORDER BY bytes DESC,path")?;
            Ok(query
                .query_map([summary.id], |r| {
                    let path: String = r.get(0)?;
                    Ok(ModelRow {
                        precision: crate::models::precision(&path, &r.get::<_, String>(2)?),
                        path,
                        bytes: r.get(1)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?)
        })?;
        grant.check_root()?;
        Ok(Self { run: summary.id, scope, models: models.into() })
    }

    pub fn page(&self, dir: &Path, offset: u32) -> Result<Vec<ModelRow>> {
        if !control(dir)?.query_row(
            "SELECT EXISTS(SELECT 1 FROM baselines WHERE id=? AND scope=?)",
            params![self.run, self.scope],
            |r| r.get::<_, bool>(0),
        )? {
            return Err("expired inventory".into());
        }
        Ok(self.models.iter().skip(offset as usize).take(51).cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_workspace_preserves_types_and_validates_every_root() -> Result<()> {
        let state = tempfile::tempdir()?;
        let root = tempfile::tempdir()?;
        let paths: Vec<_> = (0..40).map(|i| root.path().join(i.to_string())).collect();
        for p in &paths {
            std::fs::create_dir_all(p.join(".git"))?;
        }
        let ids = remember_all(state.path(), &paths)?;
        assert_eq!(list(state.path())?.len(), 40);
        assert!(
            list(state.path())?
                .iter()
                .all(|c| c.category.as_deref() == Some("Git 仓库"))
        );
        let mut count = 0;
        assert!(
            batch(state.path(), &ids, false, |_| {
                count += 1;
                count < 35
            })
            .is_err()
        );
        assert_eq!(count, 35);
        assert_eq!(batch(state.path(), &ids, false, |_| true)?.len(), 40);
        Ok(())
    }
    #[test]
    fn review_paths_preserves_narrow_scope_and_does_not_save() -> Result<()> {
        let state = tempfile::tempdir()?;
        let root = tempfile::tempdir()?;
        let child = root.path().join("child");
        std::fs::create_dir(&child)?;
        let (paths, notes) = review_paths(state.path(), &[root.path().to_owned(), child.clone(), child.clone(), child.join("missing")])?;
        assert_eq!(paths, [child.clone()]);
        assert_eq!(notes.len(), 3);
        assert!(list(state.path())?.is_empty());
        remember(state.path(), &child)?;
        let (_, notes) = review_paths(state.path(), &[root.path().to_owned()])?;
        assert!(notes.iter().any(|n| n.contains("原巡检保留")));
        assert_eq!(list(state.path())?.len(), 1);
        Ok(())
    }
    #[test]
    fn import_is_atomic_and_deduplicates() -> Result<()> {
        let state = tempfile::tempdir()?;
        let root = tempfile::tempdir()?;
        let path = root.path().to_owned();
        assert!(remember_all(state.path(), &[path.clone(), path.join("missing")]).is_err());
        assert!(list(state.path())?.is_empty());
        let ids = remember_all(state.path(), &[path.clone(), path])?;
        assert_eq!(ids[0], ids[1]);
        assert_eq!(list(state.path())?.len(), 1);
        Ok(())
    }
    #[test]
    fn restart_does_not_restore_authority_or_follow_replacements() -> Result<()> {
        let state = tempfile::tempdir()?;
        let root = tempfile::tempdir()?;
        let path = root.path().join("中文 saved test");
        fs::create_dir(&path)?;
        let dir = state.path();
        let id = remember(dir, &path)?;
        assert_eq!(remember(dir, &path)?, id);
        assert!(remember(dir, dir).is_err());
        assert!(remember(dir, &root.path().join(".codex")).is_err());
        crate::recover(dir)?;
        assert_eq!(list(dir)?.len(), 1);
        assert!(authorize(dir, id, true, |_| false).is_err());
        assert!(!authorize(dir, id, false, |_| true)?.hash);
        fs::rename(&path, root.path().join("old"))?;
        fs::create_dir(&path)?;
        assert!(authorize(dir, id, true, |_| true).is_err());
        assert!(remember(dir, &path).is_err());
        forget(dir, id)?;
        let next = remember(dir, &path)?;
        assert_ne!(id, next);
        assert!(authorize(dir, id, true, |_| panic!("stale choice")).is_err());
        assert!(
            authorize(dir, next, true, |_| {
                forget(dir, next).unwrap();
                true
            })
            .is_err()
        );
        crate::recover(dir)?;
        assert!(list(dir)?.is_empty());
        Ok(())
    }
    #[test]
    fn preview_reports_all_missing_choices_before_retry() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = tempfile::tempdir()?;
        let mut ids = Vec::new();
        for name in ["missing-a", "keep", "missing-b"] {
            let path = root.path().join(name);
            std::fs::create_dir(&path)?;
            ids.push(remember(d.path(), &path)?);
            if name != "keep" {
                std::fs::remove_dir(path)?;
            }
        }
        let mut names = vec![];
        let mut failed = vec![];
        assert!(preview_batch(d.path(), &ids, false, &mut names, &mut failed).is_err());
        assert_eq!(names.len(), 3);
        assert_eq!(failed, [names[0].clone(), names[2].clone()]);
        assert_eq!(preview_batch(d.path(), &ids[1..2], false, &mut vec![], &mut vec![])?.len(), 1);
        assert_eq!(list(d.path())?.len(), 3);
        assert!(forget_missing(d.path(), &ids).is_err());
        assert_eq!(list(d.path())?.len(), 3);
        forget_missing(d.path(), &[ids[0], ids[2]])?;
        assert_eq!(list(d.path())?[0].id, ids[1]);
        assert_eq!(list(d.path())?.len(), 1);
        assert!(root.path().join("keep").is_dir());
        assert!(!missing_folder(&root.path().join("offline/child")));
        Ok(())
    }
    #[test]
    fn batch_requires_all_confirmations_and_current_choices() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = tempfile::tempdir()?;
        let a = root.path().join("a");
        let b = root.path().join("b");
        std::fs::create_dir(&a)?;
        std::fs::create_dir(&b)?;
        let ids = [remember(d.path(), &a)?, remember(d.path(), &b)?];
        let parent = remember(d.path(), root.path())?;
        assert!(batch(d.path(), &[ids[0], ids[0]], false, |_| panic!()).is_err());
        assert!(batch(d.path(), &[parent, ids[0]], false, |_| true).is_err());
        let mut count = 0;
        assert!(
            batch(d.path(), &ids, false, |_| {
                count += 1;
                count < 2
            })
            .is_err()
        );
        crate::recover(d.path())?;
        assert_eq!(batch(d.path(), &ids, false, |_| true)?.len(), 2);
        let mut idx = 0;
        assert!(
            batch(d.path(), &ids, false, |_| {
                idx += 1;
                if idx == 2 {
                    forget(d.path(), ids[0]).unwrap()
                }
                true
            })
            .is_err()
        );
        assert!(batch(d.path(), &ids, false, |_| panic!()).is_err());
        assert_eq!(batch(d.path(), &ids[1..], false, |_| true)?.len(), 1);
        Ok(())
    }
    #[test]
    fn drive_and_extra_selection_are_independent() -> Result<()> {
        let state = tempfile::tempdir()?;
        let root = tempfile::tempdir()?;
        let dir = state.path();
        let drive = remember(dir, Path::new(r"C:\"))?;
        let extra = remember(dir, root.path())?;
        crate::recover(dir)?;
        assert_eq!(list(dir)?.len(), 2);
        // Never scan the drive in this test.
        forget(dir, drive)?;
        assert!(authorize(dir, drive, false, |_| panic!("removed")).is_err());
        let sealed: Vec<u8> = db(dir)?.query_row(
            "SELECT sealed FROM scan_choices WHERE id=?",
            [extra],
            |row| row.get(0),
        )?;
        assert!(decode(drive, &sealed).is_err());
        db(dir)?.execute("UPDATE scan_choices SET sealed=zeroblob(32)", [])?;
        assert!(list(dir)?[0].label.is_none());
        assert!(authorize(dir, extra, false, |_| panic!("tampered")).is_err());
        forget(dir, extra)?;
        Ok(())
    }
}
