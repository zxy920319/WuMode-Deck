//! Explicit UI deletion only. Automatic cleanup retains its own eligibility rules.
use super::*;
use crate::worktrees::git;

#[derive(PartialEq)]
pub struct ManualCheckout {
    repo: PathBuf,
    path: PathBuf,
    admin: PathBuf,
    branch: String,
    tip: String,
    ids: [[u8; 24]; 3],
    pub changes: usize,
}

impl ManualCheckout {
    pub fn preview(
        state: &Path,
        repo: &Path,
        path: &Path,
        branch: &str,
        tip: &str,
    ) -> Result<Self> {
        Self::inspect(state,repo,path,branch,tip,false)
    }
    fn inspect(state:&Path,repo:&Path,path:&Path,branch:&str,tip:&str,reserved:bool)->Result<Self>{
        let _repo = local_directory(repo).map_err(|_| "无法打开主仓库，请检查路径和权限")?;
        let _path = local_directory(path).map_err(|_| "工作树已移动或无法打开，请重新查看登记")?;
        let repo = repo.canonicalize()?;
        let path = path.canonicalize()?;
        if repo.starts_with(&path)
            || path.starts_with(repo.join(".git"))
            || branch.is_empty()
            || tip.is_empty()
        {
            return Err("请选择关联工作树，主仓库和 Git 内部目录不能删除".into());
        }
        check_paths(state, &path, &repo, reserved).map_err(|e| {
            if e.to_string() == "protected root" {
                "目录受保护，请查看保护清单"
            } else {
                "请先结束占用工作树的任务或恢复已暂存的目录"
            }
        })?;
        crate::worktrees::check_tree_protection(state, &path)?;
        let admin = git_dir(&path, &repo).map_err(|_| "工作树与主仓库的登记不一致，请刷新列表")?;
        if [
            "locked",
            "index.lock",
            "HEAD.lock",
            "MERGE_HEAD",
            "rebase-apply",
            "rebase-merge",
        ]
        .iter()
        .any(|name| !absent(&admin.join(name)))
        {
            return Err("Git 已锁定目录或正在执行操作，请结束操作后重试".into());
        }
        let reference = format!("refs/heads/{branch}");
        let line = marker_text(&admin.join("HEAD"))?.replace('\\', "/");
        if line != format!("ref: {reference}")
            || git(&repo, &["rev-parse", "--verify", &reference])? != tip
        {
            return Err("分支或提交已变化，请刷新列表".into());
        }
        let registered = git(&repo, &["worktree", "list", "--porcelain", "-z"])?;
        let mut matched = false;
        for (i, item) in registered.split("\0\0").enumerate() {
            let Some(name) = item
                .strip_prefix("worktree ")
                .and_then(|v| v.split('\0').next())
            else {
                continue;
            };
            let normalize = |p: &str| {
                PathBuf::from(
                    p.replace('/', "\\")
                        .trim_start_matches(r"\\?\")
                        .to_lowercase(),
                )
            };
            let target = normalize(path.to_str().ok_or("目录名称无法读取")?);
            let other = normalize(name);
            if other == target {
                if i == 0
                    || matched
                    || !item.split('\0').any(|v| v == format!("branch {reference}"))
                    || !item.split('\0').any(|v| v == format!("HEAD {tip}"))
                {
                    return Err("登记已变化，请刷新列表".into());
                }
                matched = true;
            } else if other.starts_with(&target) {
                return Err("目录内包含另一个工作树，请先单独处理它".into());
            }
        }
        if !matched {
            return Err("未找到对应的工作树登记，请刷新列表".into());
        }
        let status = git(
            &path,
            &[
                "status",
                "--porcelain=v1",
                "--no-renames",
                "-z",
                "--ignored",
                "--untracked-files=normal",
            ],
        )
        .map_err(|_| "Git 无法读取本地改动，请检查工作树权限")?;
        let ids = [
            id(&open(&repo, true)?)?,
            id(&open(&path, true)?)?,
            id(&open(&admin, true)?)?,
        ];
        Ok(Self {
            repo,
            path,
            admin,
            ids,
            branch: branch.into(),
            tip: tip.into(),
            changes: status.split_terminator('\0').count(),
        })
    }
    pub fn remove(&self, state: &Path, live: impl Fn() -> bool) -> Result<()> {
        self.execute(state,live,false)
    }
    pub(super) fn execute(&self,state:&Path,live:impl Fn()->bool,reserved:bool)->Result<()> {
        if !live() {
            return Err("操作已停止".into());
        }
        let current = Self::inspect(state, &self.repo, &self.path, &self.branch, &self.tip,reserved)?;
        if &current != self {
            return Err("确认后目录或本地改动已变化，请重新选择".into());
        }
        let raw = self
            .path
            .to_str()
            .ok_or("目录名称无法读取")?
            .trim_start_matches(r"\\?\");
        cleanup::audited(state, "checkout".into(), "tree_delete", || {
            if !live() {
                return Err("操作已停止".into());
            }
            git(&self.repo, &["worktree", "remove", "--force", "--", raw])
                .map_err(|_| "Git 未完成删除，请检查该目录是否仍被程序打开或受写入限制")?;
            if !absent(&self.path) || !absent(&self.admin) {
                return Err("目录或登记仍然存在，请重新打开列表查看".into());
            }
            Ok(())
        })
    }
}
