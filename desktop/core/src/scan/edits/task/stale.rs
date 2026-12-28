use super::*;
use std::time::SystemTime;

#[derive(PartialEq)]
struct Candidate {
    root: PathBuf,
    stamp: SystemTime,
    head: String,
    branch: String,
}

// A whole worktree container may have gone away. Require a live, pinned
// local ancestor and a missing child, never a denied read or a broken link.
fn missing_anchor(root: &Path, nested: bool) -> Result<Vec<File>> {
    if root.components().any(|c| {
        matches!(c, std::path::Component::ParentDir)
            || matches!(c,std::path::Component::Normal(s) if s.to_string_lossy().contains(':'))
    }) {
        return Err("unsupported path".into());
    }
    let mut child = root;
    loop {
        match fs::symlink_metadata(child) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err("present or inaccessible".into()),
        }
        let parent = child.parent().ok_or("no parent")?;
        match fs::symlink_metadata(parent) {
            Ok(_) => {
                let pins = local_directory(parent)?;
                if !crate::saved::missing_folder(child) {
                    return Err("changed".into());
                }
                return Ok(pins);
            }
            Err(e) if nested && e.kind() == std::io::ErrorKind::NotFound => child = parent,
            _ => return Err("offline".into()),
        }
    }
}

fn inspect(repo: &Path, slot: &Path) -> Result<Candidate> {
    inspect_inner(repo, slot, None)
}
fn inspect_inner(repo: &Path, slot: &Path, facts: Option<&serde_json::Value>) -> Result<Candidate> {
    let _slot = open(slot, true)?;
    for marker in [
        "locked",
        "index.lock",
        "HEAD.lock",
        "rebase-apply",
        "rebase-merge",
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "bisect-start",
    ] {
        if slot.join(marker).try_exists()? {
            return Err("occupied".into());
        }
    }
    let read = |name: &str| -> Result<(String, SystemTime)> {
        let mut f = open(&slot.join(name), false)?;
        let meta = f.metadata()?;
        if meta.len() > 4096 || links(&f)? != 1 {
            return Err("invalid marker".into());
        }
        let mut s = String::new();
        f.read_to_string(&mut s)?;
        let value = s.trim_end_matches(['\r', '\n']);
        if value.contains(char::is_control) {
            return Err("unsafe path".into());
        }
        Ok((value.into(), meta.modified()?))
    };
    let (path, stamp) = read("gitdir")?;
    if (facts.is_none() && stamp.elapsed()? <= Duration::from_secs(7 * 86400))
        || read("commondir")?.0 != "../.."
    {
        return Err("recent or unrelated".into());
    }
    let mut root = PathBuf::from(path);
    if root.file_name() != Some(".git".as_ref())
        || !root.pop()
        || !root.is_absolute()
        || root.components().next() != repo.components().next()
    {
        return Err("unavailable volume".into());
    }
    let _online = missing_anchor(&root, facts.is_some())?;
    let branch = read("HEAD")?
        .0
        .strip_prefix("ref: refs/heads/")
        .ok_or("detached")?
        .to_owned();
    if !branch
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || b"-_./".contains(&c))
        || branch.contains("..")
    {
        return Err("unsupported branch".into());
    }
    let head = if let Some(f) = facts {
        f[&branch]["head"].as_str().unwrap_or_default().to_owned()
    } else {
        git(
            repo,
            &["rev-parse", "--verify", &format!("refs/heads/{branch}")],
        )?
    };
    Ok(Candidate {
        root,
        stamp,
        head,
        branch,
    })
}

pub fn review(
    state: &Path,
    repo: &Path,
    live: impl Fn() -> bool,
    confirm: impl Fn(&str) -> bool,
) -> Result<usize> {
    let base = repo.join(".git/worktrees");
    let _pins = local_directory(&repo.join(".git"))?;
    let _config = config(repo)?;
    if !base.try_exists()? {
        return Ok(0);
    }
    let _entries = local_directory(&base)?;
    let mut count = 0;
    for item in fs::read_dir(&base)? {
        if !live() {
            break;
        }
        let slot = item?.path();
        let Some(name) = slot.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
        {
            continue;
        }
        let Ok(row) = inspect(repo, &slot) else {
            continue;
        };
        let dry = || {
            git(
                repo,
                &[
                    "worktree",
                    "prune",
                    "--dry-run",
                    "--verbose",
                    "--expire=7.days.ago",
                ],
            )
        };
        let eligible = |out: &str| {
            out.lines()
                .any(|line| line.starts_with(&format!("Removing worktrees/{name}: ")))
        };
        let plan = dry()?;
        if !eligible(&plan) || !live() {
            continue;
        }
        let start = Instant::now();
        if !confirm(&format!(
            "仅移出这一条 Git 登记？\n{}\n分支 {}\n登记 {} 已超过七天，目录缺失。保留分支及登记备份。",
            row.root.display(),
            row.branch,
            name
        )) {
            continue;
        }
        if !live()
            || start.elapsed() > Duration::from_secs(120)
            || dry()? != plan
            || inspect(repo, &slot)? != row
        {
            return Err("changed".into());
        }
        retire(state, repo, &slot, &row, None, &live)?;
        count += 1;
    }
    Ok(count)
}

fn retire(
    state: &Path,
    repo: &Path,
    slot: &Path,
    row: &Candidate,
    facts: Option<&serde_json::Value>,
    live: &impl Fn() -> bool,
) -> Result<()> {
    let id: String =
        control(state)?.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    let backup = repo.join(".git").join(format!("witchup-held-{id}"));
    let log = intent(
        state,
        &id,
        "retire",
        serde_json::json!({"slot":slot,"backup":backup,"root":row.root,"head":row.head}),
    )?;
    let parent = missing_anchor(&row.root, facts.is_some())?;
    if &inspect_inner(repo, slot, facts)? != row || !live() {
        return Err("changed".into());
    }
    let handle = File::options()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(slot)?;
    if handle.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || slot.join("locked").try_exists()?
        || missing_anchor(&row.root, facts.is_some()).is_err()
        || !live()
    {
        return Err("changed".into());
    }
    crate::cleanup::rename(&handle, &backup)?;
    drop(handle);
    drop(parent);
    if slot.try_exists()? || &inspect_inner(repo, &backup, facts)? != row {
        return Err("check backup".into());
    }
    verified(log)?;
    Ok(())
}

// The explicit registration picker is independent of the seven-day local task.
// Git only previews. Move exactly the chosen admin directories, never prune a repo.
type Plan = Vec<(PathBuf, Candidate)>;
fn plan(state: &Path, repo: &Path, facts: &serde_json::Value) -> Result<Plan> {
    let base = repo.join(".git/worktrees");
    let _pins = local_directory(&base)?;
    let _config = config(repo)?;
    crate::worktrees::check_tree_protection(state, repo)?;
    let dry = git(
        repo,
        &[
            "worktree",
            "prune",
            "--dry-run",
            "--verbose",
            "--expire=now",
        ],
    )?;
    let mut result = Vec::new();
    for entry in fs::read_dir(&base)?.take(256) {
        let slot = entry?.path();
        let Some(name) = slot.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
            || !dry
                .lines()
                .any(|line| line.starts_with(&format!("Removing worktrees/{name}: ")))
        {
            continue;
        }
        let Ok(row) = inspect_inner(repo, &slot, Some(facts)) else {
            continue;
        };
        if crate::worktrees::check_tree_protection(state, &row.root).is_ok() {
            result.push((slot, row));
        }
    }
    Ok(result)
}
fn key(row: &Candidate) -> String {
    row.root.to_string_lossy().replace('/', "\\").to_lowercase()
}
pub fn missing(state: &Path, repo: &Path, facts: &serde_json::Value) -> Vec<String> {
    plan(state, repo, facts)
        .unwrap_or_default()
        .iter()
        .map(|(_, r)| key(r))
        .collect()
}
pub fn selected(
    state: &Path,
    repo: &Path,
    rows: &[(String, String, String)],
    live: impl Fn() -> bool,
    confirm: impl Fn(&str) -> bool,
) -> Result<Option<Vec<String>>> {
    if rows.is_empty() || rows.len() > 256 || !live() {
        return Err("invalid selection".into());
    }
    let _pins = local_directory(&repo.join(".git/worktrees"))?;
    let _config = config(repo)?;
    let choose = |facts: &serde_json::Value| -> Result<Plan> {
        let mut options = plan(state, repo, facts)?;
        let mut out = vec![];
        for (path, b, h) in rows {
            let target = path.replace('/', "\\").to_lowercase();
            let matches = options
                .iter()
                .enumerate()
                .filter(|(_, (_, r))| key(r) == target)
                .map(|(i, _)| i)
                .collect::<Vec<_>>();
            if matches.len() != 1 {
                return Err("changed".into());
            }
            let pair = options.swap_remove(matches[0]);
            if &pair.1.branch != b || &pair.1.head != h {
                return Err("changed".into());
            }
            out.push(pair)
        }
        Ok(out)
    };
    let before = choose(&crate::worktrees::branch_facts(repo))?;
    let mut prompt = format!(
        "从以下仓库移出所选的 {} 条失效登记？\n{}\n只备份 Git 登记，保留分支，不删除工作目录或项目文件。\n",
        before.len(),
        repo.display()
    );
    for (i, (_, r)) in before.iter().enumerate() {
        let line = format!("\n{} · {}", r.branch, r.root.display());
        if prompt.encode_utf16().count() + line.encode_utf16().count() > 1550 {
            prompt.push_str(&format!("\n另有 {} 条，详见勾选清单。", before.len() - i));
            break;
        }
        prompt.push_str(&line);
    }
    let start = Instant::now();
    if !live() || !confirm(&prompt) {
        return Ok(None);
    }
    let facts = crate::worktrees::branch_facts(repo);
    if !live() || start.elapsed() > Duration::from_secs(120) || choose(&facts)? != before {
        return Err("changed".into());
    }
    let mut done = vec![];
    for ((slot, row), (path, _, _)) in before.iter().zip(rows) {
        if !live() || crate::worktrees::check_tree_protection(state, &row.root).is_err() {
            break;
        }
        if retire(state, repo, slot, row, Some(&facts), &live).is_err() {
            break;
        }
        done.push(path.clone());
    }
    Ok(Some(done))
}

#[test]
fn stale_only_selected() -> Result<()> {
    let t = tempfile::tempdir()?;
    let repo = t.path().join("repo");
    let state = t.path().join("state");
    fs::create_dir(&repo)?;
    fs::create_dir(&state)?;
    git(&repo, &["init", "-b", "main"])?;
    git(
        &repo,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "fixture",
        ],
    )?;
    let old = SystemTime::now() - Duration::from_secs(8 * 86400);
    for name in ["recent", "gone", "declined", "locked", "live", "returning"] {
        git(&repo, &["worktree", "add", "-b", name, name])?;
        let slot = repo.join(".git/worktrees").join(name);
        if name != "live" {
            fs::rename(repo.join(name), t.path().join(name))?;
        }
        if name != "recent" {
            File::options()
                .write(true)
                .open(slot.join("index"))?
                .set_modified(old)?;
            File::options()
                .write(true)
                .open(slot.join("gitdir"))?
                .set_modified(old)?;
        }
        if name == "locked" {
            fs::write(slot.join("locked"), "keep")?;
        }
    }
    let present = |name: &str| repo.join(".git/worktrees").join(name).exists();
    assert!(
        review(
            &state,
            &repo,
            || true,
            |m| {
                if m.contains("分支 returning\n") {
                    fs::rename(t.path().join("returning"), repo.join("returning")).unwrap();
                    true
                } else {
                    false
                }
            }
        )
        .is_err()
    );
    assert!(present("returning"));
    assert_eq!(
        review(&state, &repo, || true, |m| m.contains("分支 gone\n"))?,
        1
    );
    assert!(!present("gone"));
    for name in ["recent", "declined", "locked", "live", "returning"] {
        assert!(present(name));
    }
    git(
        &repo,
        &["worktree", "add", "-b", "nested", "container/sub/tree"],
    )?;
    fs::rename(repo.join("container"), t.path().join("container"))?;
    let nested = repo.join("container/sub/tree");
    let facts = crate::worktrees::branch_facts(&repo);
    let pick = [(
        nested.display().to_string(),
        "nested".to_owned(),
        facts["nested"]["head"].as_str().unwrap().to_string(),
    )];
    assert_eq!(
        selected(&state, &repo, &pick, || true, |_| true)?
            .unwrap()
            .len(),
        1
    );
    assert!(present("recent") && present("declined"));
    let facts = crate::worktrees::branch_facts(&repo);
    let list = missing(&state, &repo, &facts);
    assert_eq!(list.len(), 2, "{list:?}");
    let rows = ["recent", "declined"].map(|name| {
        (
            repo.join(name).display().to_string(),
            name.to_string(),
            facts[name]["head"].as_str().unwrap().to_string(),
        )
    });
    assert!(selected(&state, &repo, &rows, || true, |_| false)?.is_none());
    assert!(
        selected(
            &state,
            &repo,
            &rows,
            || true,
            |_| {
                fs::create_dir(repo.join("recent")).unwrap();
                true
            }
        )
        .is_err()
    );
    assert!(present("declined") && present("recent"));
    fs::remove_dir(repo.join("recent"))?;
    assert_eq!(
        selected(&state, &repo, &rows, || true, |_| true)?
            .unwrap()
            .len(),
        2
    );
    assert!(!present("declined") && !present("recent") && present("locked") && present("live"));
    assert_eq!(
        git(&repo, &["rev-parse", "recent"])?,
        git(&repo, &["rev-parse", "main"])?
    );
    assert_eq!(
        git(&repo, &["rev-parse", "gone"])?,
        git(&repo, &["rev-parse", "main"])?
    );
    Ok(())
}
