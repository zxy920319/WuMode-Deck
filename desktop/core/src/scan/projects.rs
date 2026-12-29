//! Local registrations store either a location or a legacy revocable saved selection.
//! Neither record is a scan, edit or execution grant.
use super::*;
use crate::{
    coordinator::local_data,
    store::{Change, Folder, Item},
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
type Id = [u8; 16];
#[derive(Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: Id,
    pub version: u32,
    pub name: String,
    pub root: Id,
    pub archived: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(default)]
    pub added: u64,
}
impl Project {
    pub(super) fn label(&self) -> String {
        format!(
            "{} · {:02x}{:02x}{:02x}{:02x}",
            self.name, self.id[0], self.id[1], self.id[2], self.id[3]
        )
    }
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    pub id: Id,
    pub version: u32,
}
fn db(dir: &Path) -> Result<Connection> {
    let c = control(dir)?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS project_book(id BLOB PRIMARY KEY,version INTEGER NOT NULL,sealed BLOB NOT NULL CHECK(length(sealed)<=8192));")?;
    Ok(c)
}
fn entropy(id: Id, version: u32) -> [u8; 32] {
    Sha256::new()
        .chain_update(b"local-project-v1")
        .chain_update(id)
        .chain_update(version.to_le_bytes())
        .finalize()
        .into()
}
fn all(c: &Connection) -> Result<Vec<Project>> {
    let mut q = c.prepare("SELECT id,version,sealed FROM project_book ORDER BY rowid LIMIT 129")?;
    let mut rows = q.query([])?;
    let mut result = Vec::new();
    while let Some(r) = rows.next()? {
        let id = r.get(0)?;
        let version = r.get(1)?;
        let v: Vec<u8> = r.get(2)?;
        let item: Project = serde_json::from_slice(&local_data(entropy(id, version), &v, false)?)?;
        if item.id != id || item.version != version || result.len() >= 128 {
            return Err("invalid registration".into());
        }
        result.push(item)
    }
    Ok(result)
}
pub fn list(dir: &Path) -> Result<Vec<Project>> {
    all(&db(dir)?)
}
fn existing(records: &[Project], rev: Revision) -> Result<&Project> {
    records
        .iter()
        .find(|r| r.id == rev.id && r.version == rev.version && !r.archived)
        .ok_or("stale registration".into())
}
/// Selected by a trusted native picker. Its path never comes from web IPC.
pub struct Candidate {
    pub id: Id,
    pub label: String,
}
pub fn inspect(dir: &Path, chosen: &Path) -> Result<Candidate> {
    let grant = Grant::local(chosen, &[dir.to_owned()], false)?;
    Ok(Candidate {
        id: grant.scope()?[..16].try_into()?,
        label: saved::label(&grant.root)?,
    })
}

/// Keep the same native directory handles across confirmation and use.
pub fn pin(dir: &Path, chosen: &Candidate) -> Result<Grant> {
    let grant = Grant::local(Path::new(&chosen.label), &[dir.to_owned()], false)?;
    if grant.scope()?[..16] != chosen.id || saved::label(&grant.root)? != chosen.label {
        return Err("root changed".into());
    }
    Ok(grant)
}

pub fn resolve(dir: &Path, item: &Project) -> Result<PathBuf> {
    if item.archived {
        return Err("archived".into());
    }
    if let Some(path) = &item.location {
        let candidate = inspect(dir, Path::new(path))?;
        if candidate.id != item.root {
            return Err("root changed".into());
        }
        return Ok(candidate.label.into());
    }
    let mut repo = PathBuf::new();
    saved::authorize(dir, item.root, false, |path| {
        repo = path.into();
        true
    })?;
    Ok(repo)
}

pub fn register(
    dir: &Path,
    chosen: &Candidate,
    name: &str,
    confirm: impl FnOnce(&str, &str) -> bool,
) -> Result<Project> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > 60
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return Err("name".into());
    }
    let grant = pin(dir, chosen)?;
    if !confirm(name, &chosen.label) {
        return Err("declined".into());
    }
    let saved = saved::list(dir)?;
    let mut c = db(dir)?;
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let records = all(&tx)?;
    if records.len() >= 128 {
        return Err("limit".into());
    }
    grant.check_root()?;
    for old in records.iter().filter(|r| !r.archived) {
        let label = old.location.as_ref().or_else(|| {
            saved
                .iter()
                .find(|s| s.id == old.root)
                .and_then(|s| s.label.as_ref())
        });
        if old.root == chosen.id
            || label.is_some_and(|s| s.to_lowercase() == chosen.label.to_lowercase())
        {
            return Err("path conflict".into());
        }
        if old.name.to_lowercase() == name.to_lowercase() {
            return Err("name conflict".into());
        }
    }
    let item = Project {
        id: tx.query_row("SELECT randomblob(16)", [], |r| r.get(0))?,
        version: 1,
        name: name.into(),
        root: chosen.id,
        archived: false,
        location: Some(chosen.label.clone()),
        added: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis() as u64,
    };
    let sealed = local_data(
        entropy(item.id, item.version),
        &serde_json::to_vec(&item)?,
        true,
    )?;
    tx.execute(
        "INSERT INTO project_book VALUES(?,?,?)",
        params![item.id, item.version, sealed],
    )?;
    tx.commit()?;
    Ok(item)
}

pub fn update(
    dir: &Path,
    rev: Option<Revision>,
    edit: Option<(String, Id)>,
    confirm: impl FnOnce(&str, &str) -> bool,
) -> Result<Project> {
    let mut c = db(dir)?;
    let records = all(&c)?;
    let mut item = if let Some(r) = rev {
        existing(&records, r)?.clone()
    } else {
        if records.len() >= 128 || edit.is_none() {
            return Err("registration limit".into());
        }
        Project {
            id: c.query_row("SELECT randomblob(16)", [], |r| r.get(0))?,
            version: 0,
            name: String::new(),
            root: [0; 16],
            archived: false,
            location: None,
            added: 0,
        }
    };
    let _grant = if let Some((name, root)) = edit {
        if name.trim() != name
            || name.is_empty()
            || name.chars().count() > 100
            || name
                .chars()
                .any(|c| !c.is_alphanumeric() && !" ._-".contains(c))
        {
            return Err("name".into());
        }
        item.location = None;
        item.name = name;
        item.root = root;
        Some(saved::authorize(dir, root, false, |path| {
            confirm(&item.label(), path)
        })?)
    } else {
        if !confirm(&item.label(), "仅归档登记，保留目录和扫描历史") {
            return Err("declined".into());
        }
        item.archived = true;
        None
    };
    item.version = item.version.checked_add(1).ok_or("version")?;
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let records = all(&tx)?;
    if let Some(rev) = rev {
        existing(&records, rev)?;
    } else if records.len() >= 128 {
        return Err("limit".into());
    }
    if !item.archived
        && (!tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM scan_choices WHERE id=?)",
            [item.root],
            |r| r.get::<_, bool>(0),
        )? || records.iter().any(|r| {
            r.id != item.id
                && !r.archived
                && (r.root == item.root
                    // Legacy saved selections disambiguate equal names by root and ID.
                    // Location-only registrations always reserve their display name.
                    || (r.location.is_some() && r.name.to_lowercase() == item.name.to_lowercase())
                    || r.location.as_ref().is_some_and(|s| {
                        _grant.as_ref().is_some_and(|g| {
                            saved::label(&g.root)
                                .ok()
                                .is_some_and(|label| label.to_lowercase() == s.to_lowercase())
                        })
                    }))
        }))
    {
        return Err("conflict".into());
    }
    let v = local_data(
        entropy(item.id, item.version),
        &serde_json::to_vec(&item)?,
        true,
    )?;
    tx.execute("INSERT INTO project_book VALUES(?,?,?) ON CONFLICT(id) DO UPDATE SET version=excluded.version,sealed=excluded.sealed",params![item.id,item.version,v])?;
    tx.commit()?;
    Ok(item)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub rev: Revision,
    pub scan: i64,
    pub offset: u32,
    pub filter: String,
    pub folders: bool,
    pub duplicates: bool,
}
#[derive(Serialize)]
pub struct Page {
    pub files: Vec<Item>,
    pub folders: Vec<Folder>,
    pub more: bool,
    pub change: Option<Change>,
    pub device: String,
}
pub fn query(dir: &Path, q: Query, confirm: impl FnOnce(&str, &str) -> bool) -> Result<Page> {
    if q.offset > 10_000_000
        || !q.offset.is_multiple_of(50)
        || q.filter.len() > 512
        || q.filter.contains(['/', ':', '\0'])
        || q.filter.starts_with('\\')
        || q.filter
            .split('\\')
            .any(|p| matches!(p, "." | "..") || private(p))
        || q.folders && q.duplicates
    {
        return Err("invalid query".into());
    }
    let c = db(dir)?;
    let records = all(&c)?;
    let item = existing(&records, q.rev)?;
    let mut grant = saved::authorize(dir, item.root, false, |path| confirm(&item.label(), path))?;
    let policy: i64 = c.query_row("SELECT policy FROM scan_policy WHERE id=?", [q.scan], |r| {
        r.get(0)
    })?;
    match policy {
        3 => {}
        4 => grant = grant.quick()?,
        _ => return Err("unsupported scan".into()),
    }
    let check = || -> Result<()> {
        grant.check_root()?;
        existing(&all(&c)?, q.rev)?;
        let valid:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM baselines JOIN scan_policy USING(id) WHERE id=? AND scope=? AND policy=?) AND EXISTS(SELECT 1 FROM scan_choices WHERE id=?)",params![q.scan,grant.index_scope()?,policy,item.root],|r|r.get(0))?;
        if !valid {
            return Err("scope mismatch".into());
        }
        Ok(())
    };
    check()?;
    let change = crate::history(dir)?
        .into_iter()
        .find(|r| r.id == q.scan)
        .ok_or("expired")?
        .change;
    let mut files = Vec::new();
    let mut folders = Vec::new();
    if q.folders {
        folders = crate::folders(dir, q.scan, &q.filter, q.offset)?
    } else {
        files = crate::selected_page(
            dir,
            q.scan,
            &q.filter,
            q.offset,
            false,
            q.duplicates.then_some(0),
        )?
    }
    let more = files.len() > 50 || folders.len() > 50;
    files.truncate(50);
    folders.truncate(50);
    check()?;
    let mut name = [0u16; 256];
    let mut len = name.len() as u32;
    if unsafe {
        windows_sys::Win32::System::WindowsProgramming::GetComputerNameW(
            name.as_mut_ptr(),
            &mut len,
        )
    } == 0
    {
        return Err(io::Error::last_os_error().into());
    }
    Ok(Page {
        files,
        folders,
        more,
        change,
        device: String::from_utf16(&name[..len as usize])?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_registration_is_not_a_scan_or_saved_directory() -> Result<()> {
        let state = tempfile::tempdir()?;
        let dir = state.path();
        let a = tempfile::tempdir()?;
        let b = tempfile::tempdir()?;
        fs::write(a.path().join("keep.txt"), "keep")?;
        let first = inspect(dir, a.path())?;
        let second = inspect(dir, b.path())?;
        assert!(register(dir, &first, " ", |_, _| panic!()).is_err());
        assert!(register(dir, &first, "cancel", |_, _| false).is_err());
        assert!(list(dir)?.is_empty());
        let item = register(dir, &first, " Alpha ", |n, _| n == "Alpha")?;
        assert_eq!(item.name, "Alpha");
        assert!(register(dir, &second, "aLPHA", |_, _| true).is_err());
        assert!(
            register(
                dir,
                &inspect(dir, &a.path().join("."))?,
                "different",
                |_, _| true
            )
            .is_err()
        );
        assert_eq!(
            resolve(dir, &item)?.canonicalize()?,
            a.path().canonicalize()?
        );
        assert!(saved::list(dir)?.is_empty());
        assert!(crate::history(dir)?.is_empty());
        assert_eq!(fs::read_dir(a.path())?.count(), 1);
        assert_eq!(fs::read_to_string(a.path().join("keep.txt"))?, "keep");
        b.close()?;
        assert!(register(dir, &second, "gone", |_, _| true).is_err());
        assert_eq!(list(dir)?.len(), 1);
        Ok(())
    }
    #[test]
    fn rechecks_identity_and_concurrent_registration_at_confirmation() -> Result<()> {
        let state = tempfile::tempdir()?;
        let dir = state.path();
        let a = tempfile::tempdir()?;
        let b = tempfile::tempdir()?;
        let first = inspect(dir, a.path())?;
        let second = inspect(dir, b.path())?;
        let tampered = Candidate {
            id: first.id,
            label: second.label.clone(),
        };
        assert!(pin(dir, &tampered).is_err());
        let result = register(dir, &first, "Draft", |_, _| {
            register(dir, &second, "draft", |_, _| true).is_ok()
        });
        assert!(result.is_err());
        let items = list(dir)?;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].root, second.id);
        assert!(saved::list(dir)?.is_empty());
        Ok(())
    }
    #[test]
    fn scoped_project_versions_and_pages() -> Result<()> {
        let state = tempfile::tempdir()?;
        let dir = state.path();
        let a = tempfile::tempdir()?;
        let b = tempfile::tempdir()?;
        let first = saved::remember(dir, a.path())?;
        let second = saved::remember(dir, b.path())?;
        let p = update(dir, None, Some(("alpha".into(), first)), |_, _| true)?;
        let rev = Revision {
            id: p.id,
            version: 1,
        };
        let scope = saved::authorize(dir, first, false, |_| true)?.scope()?;
        let c = control(dir)?;
        c.execute_batch("INSERT INTO scans(id,status,files,bytes) VALUES(1,'complete',101,101); INSERT INTO scan_policy VALUES(1,3)")?;
        c.execute("INSERT INTO baselines VALUES(1,?,2,1,1,9)", [scope])?;
        let idx = inventory(dir)?;
        for i in 0..101 {
            idx.execute(
                "INSERT INTO entries VALUES (1,?,1,1,'other',zeroblob(32))",
                [format!("x\\{i:03}.txt")],
            )?;
        }
        idx.execute_batch("INSERT INTO checkpoint VALUES(1,101,101)")?;
        let request = |rev, offset| Query {
            rev,
            scan: 1,
            offset,
            filter: String::new(),
            folders: false,
            duplicates: false,
        };
        assert!(query(dir, request(rev, 0), |_, _| false).is_err());
        let mut names = std::collections::BTreeSet::new();
        for offset in [0, 50, 100, 150] {
            let result = query(dir, request(rev, offset), |_, _| true)?;
            assert_eq!(result.more, offset < 100);
            assert!(!result.device.is_empty());
            assert_eq!(result.change, crate::history(dir)?[0].change);
            for f in result.files {
                assert!(names.insert(f.path))
            }
        }
        assert_eq!(names.len(), 101);
        c.execute("UPDATE scan_policy SET policy=4", [])?;
        assert!(query(dir, request(rev, 0), |_, _| true).is_err());
        let quick = saved::authorize(dir, first, false, |_| true)?.quick()?;
        c.execute("UPDATE baselines SET scope=?", [quick.index_scope()?])?;
        assert_eq!(query(dir, request(rev, 0), |_, _| true)?.files.len(), 50);
        let mut duplicates = request(rev, 0);
        duplicates.duplicates = true;
        assert!(query(dir, duplicates, |_, _| true)?.files[0].duplicate);
        assert!(query(dir, request(rev, 10_000_050), |_, _| panic!()).is_err());
        assert!(query(dir, request(rev, 1), |_, _| panic!()).is_err());
        let mut tree = request(rev, 0);
        tree.folders = true;
        assert_eq!(query(dir, tree, |_, _| true)?.folders[0].files, 101);
        for bad in ["..\\", r"C:\", r".git\", r"\\server"] {
            let mut q = request(rev, 0);
            q.filter = bad.into();
            assert!(query(dir, q, |_, _| panic!()).is_err())
        }
        let p = update(dir, Some(rev), Some(("beta".into(), second)), |_, _| true)?;
        assert!(update(dir, Some(rev), None, |_, _| panic!()).is_err());
        assert!(query(dir, request(rev, 0), |_, _| panic!()).is_err());
        let rev = Revision {
            id: p.id,
            version: 2,
        };
        assert!(query(dir, request(rev, 0), |_, _| true).is_err());
        let p = update(dir, Some(rev), None, |_, _| true)?;
        assert_eq!(p.version, 3);
        assert!(list(dir)?[0].archived);
        assert!(b.path().is_dir());
        assert!(
            query(
                dir,
                request(
                    Revision {
                        id: p.id,
                        version: 3
                    },
                    0
                ),
                |_, _| panic!()
            )
            .is_err()
        );
        Ok(())
    }
}
