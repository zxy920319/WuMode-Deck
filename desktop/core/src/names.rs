//! Current WuMode paths and executable identities.
use std::path::{Path, PathBuf};
pub const DB_NAME: &str = "wumode.db";
pub const PROJECT_DIR: &str = ".wumode";
pub const VAULT_HOLD: &str = ".wumode-vault-hold";
pub const HELD_PREFIX: &str = ".wumode-held-";
pub const PARKED_SUFFIX: &str = ".wumode-parked";
pub const VAULT_DISABLED: &str = ".wumode-vault-disabled";
pub const PREVIEW_ID: &str = "app.wumode.desktop.preview";
pub const LOCALRC_ID: &str = "app.wumode.desktop.localrc";
pub const WORKTREE042_ID: &str = "app.wumode.desktop.worktree042";
pub const CLI_EXE: &str = "wumode.exe";
pub const CLIENT_EXE: &str = "wumode-client.exe";
pub const SKILL_DIR: &str = "wumode";
pub const URI_SCHEME: &str = "wumode-core";
pub const WORKER_VERSION_PREFIX: &str = "wumode-file-worker";

pub fn db_path(dir: &Path) -> PathBuf {
    dir.join(DB_NAME)
}
pub fn project_marker(repo: &Path) -> PathBuf {
    repo.join(PROJECT_DIR).join("project.yaml")
}
pub fn has_project_marker(repo: &Path) -> bool {
    project_marker(repo).is_file()
}
pub fn worktrees_dir(repo: &Path) -> PathBuf {
    repo.join(PROJECT_DIR).join("worktrees")
}
pub fn is_worktrees_parent(repo: &Path, parent: &Path) -> bool {
    parent == worktrees_dir(repo)
}
pub fn is_project_private(name: &str) -> bool {
    name == PROJECT_DIR
}
pub fn is_vault_hold(name: &str) -> bool {
    name == VAULT_HOLD
}
pub fn is_held_name(name: &str) -> bool {
    name.starts_with(HELD_PREFIX)
}
pub fn held_dir(tool: &str) -> String {
    format!("{HELD_PREFIX}{tool}")
}
pub fn vault_hold_path(root: &Path) -> PathBuf {
    root.join(VAULT_HOLD)
}
pub fn strip_parked_suffix(name: &str) -> &str {
    name.strip_suffix(PARKED_SUFFIX).unwrap_or(name)
}
pub fn parked_sibling(path: &Path) -> PathBuf {
    parked_path(path)
}
pub fn is_vault_disabled(name: &str) -> bool {
    name.ends_with(VAULT_DISABLED)
}
pub fn strip_vault_disabled(name: &str) -> Option<&str> {
    name.strip_suffix(VAULT_DISABLED)
}
pub fn is_parked(name: &str) -> bool {
    name.ends_with(PARKED_SUFFIX)
}
pub fn parked_path(path: &Path) -> PathBuf {
    let mut held = path.as_os_str().to_os_string();
    held.push(PARKED_SUFFIX);
    PathBuf::from(held)
}

pub fn cli_image(home: &Path) -> PathBuf {
    // Side-by-side Deck packages can carry their own pinned CLI. All callers
    // still verify the build digest before launch, including project refresh.
    if let Some(bundled) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("cli").join(CLI_EXE)))
        .filter(|path| path.is_file())
    {
        return bundled;
    }

    home.join(".local").join("bin").join(CLI_EXE)
}
pub fn client_image(dir: &Path) -> PathBuf {
    dir.join(CLIENT_EXE)
}
pub fn skill_file(home: &Path) -> PathBuf {
    home.join(".agents/skills").join(SKILL_DIR).join("SKILL.md")
}
pub fn is_cli_exe(name: &str) -> bool {
    name.eq_ignore_ascii_case(CLI_EXE)
}
pub fn worker_version_line(version: &str) -> String {
    format!("{WORKER_VERSION_PREFIX} {version} WF01")
}
pub fn worker_version_matches(line: &str, version: &str) -> bool {
    line == worker_version_line(version)
}
pub fn preview_dir(parent: &Path) -> PathBuf {
    parent.join(PREVIEW_ID)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_fallback_to_retired_paths() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        std::fs::create_dir(p.join(".witchup")).unwrap();
        std::fs::write(p.join(".witchup/project.yaml"), b"project_slug: demo").unwrap();
        std::fs::write(p.join("witchup.db"), b"old").unwrap();
        assert!(!has_project_marker(p));
        assert!(!db_path(p).exists());
        assert!(!is_cli_exe("witchup.exe"));
        assert!(!worker_version_matches("witchup-file-worker 1 WF01", "1"));
        assert!(worker_version_matches("wumode-file-worker 1 WF01", "1"));
        assert_eq!(std::fs::read(p.join("witchup.db")).unwrap(), b"old");
    }
}
