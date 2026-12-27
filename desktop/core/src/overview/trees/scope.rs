use super::*;
pub(crate) fn model_changes(
    repo: &Path,
    checkout: &crate::scan::edits::task::TaskTree,
    session: &str,
    head: &str,
    branch: &str,
    files: &HashSet<String>,
) -> Option<HashSet<String>> {
    use crate::meter::structure::{file_id, signature};
    let root = checkout.path();
    if files.is_empty() || normal(root) == normal(repo) || !oid(head) {
        return None;
    }
    let _pins = linked(root, repo)?;
    let end = Instant::now() + Duration::from_secs(5);
    let valid = || {
        git(root, &["rev-parse", "HEAD"], end).is_some_and(|s| s.trim() == head)
            && git(root, &["symbolic-ref", "--short", "HEAD"], end)
                .is_some_and(|s| s.trim() == branch)
    };
    if !valid() {
        return None;
    }
    let names = git(
        root,
        &[
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=all",
            "HEAD",
            "--",
        ],
        end,
    )?;
    let mut out = HashSet::new();
    for name in names.split_terminator('\0') {
        let path = root.join(name);
        let Some(file) = file_id(session, &path).filter(|id| files.contains(id)) else {
            continue;
        };
        // The authorized TaskTree itself lives under .wumode/worktrees.
        // Reject private or non-normal components inside that pinned tree.
        if !Path::new(name)
            .components()
            .all(|c| matches!(c,Component::Normal(n) if !scan::private(&n.to_string_lossy())))
        {
            return None;
        }
        let _dir = scan::local_directory(path.parent()?).ok()?;
        let f = scan::open(&path, false).ok()?;
        if scan::links(&f).ok()? != 1 {
            return None;
        }
        let diff = git(
            root,
            &[
                "--literal-pathspecs",
                "diff",
                "--no-color",
                "--no-renames",
                "--no-ext-diff",
                "--no-textconv",
                "--ignore-submodules=all",
                "-U0",
                "HEAD",
                "--",
                name,
            ],
            end,
        )?;
        if let Some(sig) = signature(&file, &diff) {
            out.insert(sig);
        }
    }
    valid().then_some(out)
}
