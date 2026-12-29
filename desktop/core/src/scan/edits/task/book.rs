//! Encrypted user-facing task state. These records grant no access to a checkout.
use super::*;

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Pending,
    Running,
    Paused,
    Completed,
    Interrupted,
}

#[derive(Serialize, Deserialize)]
pub struct Task {
    pub branch: String,
    pub repo: PathBuf,
    pub path: PathBuf,
    pub title: String,
    pub codex: bool,
    pub updated: u64,
    pub phase: Phase,
    pub result: String,
}

fn db(state: &Path) -> Result<Connection> {
    let c = control(state)?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS deck_tasks(branch TEXT PRIMARY KEY, updated INTEGER NOT NULL, sealed BLOB NOT NULL)")?;
    Ok(c)
}
fn decode(branch: &str, data: &[u8]) -> Result<Task> {
    let item: Task = serde_json::from_slice(&local_data(
        Sha256::digest(format!("deck-task-v1:{branch}")).into(),
        data,
        false,
    )?)?;
    if item.branch != branch {
        return Err("invalid task".into());
    }
    Ok(item)
}
fn save(c: &Connection, item: &mut Task) -> Result<()> {
    item.updated = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis() as u64)
        .max(item.updated + 1);
    let sealed = local_data(
        Sha256::digest(format!("deck-task-v1:{}", item.branch)).into(),
        &serde_json::to_vec(item)?,
        true,
    )?;
    c.execute("INSERT INTO deck_tasks VALUES(?,?,?) ON CONFLICT(branch) DO UPDATE SET updated=excluded.updated, sealed=excluded.sealed",
        params![item.branch,item.updated,sealed])?;
    Ok(())
}
pub fn list(state: &Path) -> Result<Vec<Task>> {
    let c = db(state)?;
    let mut q = c.prepare(
        "SELECT branch,sealed FROM deck_tasks ORDER BY updated DESC,rowid DESC LIMIT 100",
    )?;
    let mut rows = q.query([])?;
    let mut out = vec![];
    while let Some(row) = rows.next()? {
        out.push(decode(
            &row.get::<_, String>(0)?,
            &row.get::<_, Vec<u8>>(1)?,
        )?);
    }
    Ok(out)
}

/// Check directory identity and the right to create a child. Opening the
/// directory handle performs no probe write or Git command.
pub fn destination(state: &Path, repo: &Path, parent: &Path) -> Result<()> {
    let source = Grant::local(repo, &[state.to_owned()], false)?;
    let target = Grant::local(parent, &[state.to_owned()], false)?;
    let source = source.root.to_string_lossy().to_lowercase();
    let target = target.root.to_string_lossy().to_lowercase();
    if Path::new(&target).starts_with(&source)
        || Path::new(&source).starts_with(&target)
        || cleanup::blocked(parent)
    {
        return Err("invalid destination".into());
    }
    let _handle = File::options()
        .access_mode(FILE_ADD_SUBDIRECTORY)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(parent)?;
    Ok(())
}

pub fn create(state: &Path, tree: &TaskTree, title: &str, codex: bool) -> Result<Task> {
    let mut item = Task {
        branch: tree.branch.clone(),
        repo: tree.repo.clone(),
        path: tree.root.clone(),
        title: title.to_owned(),
        codex,
        updated: 0,
        phase: Phase::Pending,
        result: String::new(),
    };
    save(&db(state)?, &mut item)?;
    Ok(item)
}

fn change(
    state: &Path,
    branch: &str,
    expected: u64,
    change: impl FnOnce(&mut Task) -> Result<()>,
) -> Result<Task> {
    let mut c = db(state)?;
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let data: Vec<u8> = tx.query_row(
        "SELECT sealed FROM deck_tasks WHERE branch=? AND updated=?",
        params![branch, expected],
        |r| r.get(0),
    )?;
    let mut item = decode(branch, &data)?;
    change(&mut item)?;
    save(&tx, &mut item)?;
    tx.commit()?;
    Ok(item)
}

/// Manual status only. No process control or file operation is implied.
pub fn manual(state: &Path, branch: &str, expected: u64, next: Phase) -> Result<()> {
    use Phase::*;
    change(state, branch, expected, |item| {
        if item.codex && next == Pending && matches!(item.phase, Pending | Interrupted) {
            item.codex = false;
        } else if item.codex
            || !matches!(
                (item.phase, next),
                (Pending | Paused, Running) | (Running, Paused | Completed)
            )
        {
            return Err("invalid manual transition".into());
        }
        item.phase = next;
        Ok(())
    })?;
    Ok(())
}

/// A live in-memory native tree is always required. The prompt and paths are
/// the ones recorded at creation, never fresh input from the webview.
pub fn execute(
    state: &Path,
    tree: &TaskTree,
    branch: &str,
    expected: u64,
    confirm: impl Fn(&str) -> bool,
    live: impl Fn() -> bool,
) -> Result<()> {
    if tree.branch != branch || !live() {
        return Err("stale authorization".into());
    }
    let task = change(state, branch, expected, |item| {
        if !item.codex
            || item.phase != Phase::Pending
            || item.path != tree.root
            || item.repo != tree.repo
        {
            return Err("stale task".into());
        }
        // Persist an interruption marker before crossing the process boundary.
        // A crash cannot leave an auto-retryable or permanently running operation.
        item.phase = Phase::Interrupted;
        Ok(())
    })?;
    let result = tree.codex(state, &task.title, confirm, live)?;
    if result == "已取消调用" {
        return Err("declined".into());
    }
    change(state, branch, task.updated, |item| {
        item.phase = Phase::Completed;
        item.result = result.chars().take(16384).collect();
        Ok(())
    })?;
    Ok(())
}

#[cfg(test)]
#[test]
fn isolated_manual_and_one_shot_tasks() -> Result<()> {
    let tmp = tempfile::Builder::new().prefix("wu-book-").tempdir()?;
    let repo = tmp.path().join("repo");
    let parent = tmp.path().join("copies");
    let state = tmp.path().join("state");
    for p in [&repo, &parent, &state] {
        fs::create_dir(p)?;
    }
    git(&repo, &["init", "-b", "main"])?;
    fs::create_dir(repo.join("src"))?;
    fs::write(repo.join("src/demo.rs"), "before")?;
    git(&repo, &["add", "."])?;
    git(
        &repo,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-m",
            "fixture",
        ],
    )?;
    fs::write(repo.join("src/demo.rs"), "uncommitted")?;
    destination(&state, &repo, &parent)?;
    assert!(destination(&state, &repo, &repo).is_err());
    assert!(destination(&state, &repo, &repo.join("src")).is_err());
    assert_eq!(fs::read_dir(&parent)?.count(), 0);
    assert!(TaskTree::prepare(&state, &repo, &parent, |_| false, || true).is_err());
    assert!(list(&state)?.is_empty());
    let tree = TaskTree::prepare(&state, &repo, &parent, |_| true, || true)?;
    let item = create(&state, &tree, "draft", false)?;
    assert_eq!(list(&state)?[0].phase, Phase::Pending);
    assert_eq!(fs::read_to_string(item.path.join("src/demo.rs"))?, "before");
    for phase in [
        Phase::Running,
        Phase::Paused,
        Phase::Running,
        Phase::Completed,
    ] {
        let version = list(&state)?[0].updated;
        manual(&state, &item.branch, version, phase)?;
        assert!(manual(&state, &item.branch, version, phase).is_err());
        assert_eq!(list(&state)?[0].phase, phase);
    }
    drop(tree);
    let tree = TaskTree::prepare(&state, &repo, &parent, |_| true, || true)?;
    let tool = create(&state, &tree, "offline-proposal-fixture", true)?;
    assert!(manual(&state, &tool.branch, tool.updated, Phase::Running).is_err());
    assert!(
        execute(
            &state,
            &tree,
            &item.branch,
            tool.updated,
            |_| panic!(),
            || true
        )
        .is_err()
    );
    execute(&state, &tree, &tool.branch, tool.updated, |_| true, || true)?;
    assert!(
        execute(
            &state,
            &tree,
            &tool.branch,
            tool.updated,
            |_| panic!(),
            || true
        )
        .is_err()
    );
    assert_eq!(list(&state)?[0].phase, Phase::Completed);
    assert_eq!(fs::read_to_string(repo.join("src/demo.rs"))?, "uncommitted");
    assert!(!repo.join("receipt.md").exists());
    assert_eq!(fs::read_dir(&parent)?.count(), 2);
    Ok(())
}
