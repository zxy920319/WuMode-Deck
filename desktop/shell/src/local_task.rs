use super::*;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use wumode_core::{
    edits::task::{TaskTree, book},
    projects,
};

struct Selection {
    id: u64,
    repo: std::path::PathBuf,
    parent: std::path::PathBuf,
    root: Option<[u8; 16]>,
}

fn project_path(dir: &std::path::Path, id: [u8; 16]) -> Result<std::path::PathBuf, String> {
    let invalid = "本机项目或目录授权已变化，请重新选择。";
    let item = projects::list(dir)
        .map_err(|_| invalid)?
        .into_iter()
        .find(|p| !p.archived && p.root == id)
        .ok_or(invalid)?;
    projects::resolve(dir, &item).map_err(|_| invalid.into())
}

fn codex_ready() -> bool {
    use wumode_core::tools::{Tool, harness, package::Package};
    matches!(
        Package::verify(Tool::Codex).and_then(|p| harness::check_native(&p)),
        Ok(harness::Preflight::Codex {
            authenticated: true,
            flags: true,
            ..
        })
    )
}

struct Draft {
    id: u64,
    repo: projects::Candidate,
    parent: Option<projects::Candidate>,
    root: Option<[u8; 16]>,
}

#[derive(Default)]
pub(super) struct Scope {
    generation: AtomicU64,
    pub(super) candidate: Mutex<Option<projects::Candidate>>,
    draft: Mutex<Option<Draft>>,
    pending: Mutex<Option<(String, TaskTree)>>,
    selection: Mutex<Option<Selection>>,
    current: Mutex<Option<(u64, bool, TaskTree)>>,
}
impl Scope {
    pub(super) fn idle(&self) -> bool {
        self.current.try_lock().is_ok_and(|task| task.is_none())
    }
    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut draft) = self.draft.try_lock() {
            *draft = None;
        }
        if let Ok(mut pending) = self.pending.try_lock() {
            *pending = None;
        }
        if let Ok(mut choice) = self.selection.try_lock() {
            *choice = None;
        }
        if let Ok(mut slot) = self.current.try_lock() {
            *slot = None
        }
    }
}
#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Codex {
        id: u64,
        prompt: String,
    },
    Dsh {
        id: u64,
        prompt: String,
    },
    Agy {
        id: u64,
        prompt: String,
    },
    Grok {
        id: u64,
        prompt: String,
    },
    Codebuddy {
        id: u64,
        prompt: String,
    },
    LatestCodex,
    Repository {
        root: Option<[u8; 16]>,
    },
    Destination {
        selection: u64,
    },
    CheckCodex,
    Create {
        selection: u64,
        title: String,
        codex: bool,
        once: bool,
    },
    Progress {
        branch: String,
        updated: u64,
        phase: book::Phase,
    },
    Execute {
        branch: String,
        updated: u64,
    },
    Install {
        id: u64,
    },
    RemoveTree {
        id: u64,
    },
    ReviewStale,
    Choose {
        root: Option<[u8; 16]>,
    },
    Begin {
        task: bool,
        selection: u64,
    },
    Edit {
        id: u64,
        name: String,
        action: String,
        text: String,
        source: Option<[u8; 16]>,
    },
}
#[derive(Serialize)]
pub struct Reply {
    id: u64,
    message: String,
    ended: bool,
}
#[tauri::command]
pub fn end_local_task(state: State<Arc<Desktop>>, window: tauri::WebviewWindow) {
    if window.label() == "main" {
        state.local_task.stop()
    }
}
#[tauri::command]
pub async fn local_task(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    request: Request,
) -> Result<Reply, String> {
    if !crate::product_enabled() || window.label() != "main" {
        return Err("仅限受信主窗口".into());
    }
    let d = state.inner().clone();
    let epoch = d.local_task.generation.load(Ordering::Acquire);
    tauri::async_runtime::spawn_blocking(move || evaluate(d, window, request, epoch))
        .await
        .map_err(|_| "任务中断")?
}
fn evaluate(
    d: Arc<Desktop>,
    window: tauri::WebviewWindow,
    request: Request,
    epoch: u64,
) -> Result<Reply, String> {
    let scope = &d.local_task;
    let mut slot = scope.current.try_lock().map_err(|_| "另有操作进行中")?;
    let live = || {
        scope.generation.load(Ordering::Acquire) == epoch
            && window.is_visible().unwrap_or(false)
            && d.job.lock().is_ok_and(|j| !j.paused && !j.quitting)
    };
    let confirm = |msg: &str| {
        live() && cleanup::confirm_action(&window, msg, "本机任务 · 核对授权") && live()
    };
    if !live() {
        return Err("授权已结束".to_owned());
    }
    if slot.is_some()
        && matches!(
            request,
            Request::Repository { .. }
                | Request::Destination { .. }
                | Request::Create { .. }
                | Request::Execute { .. }
        )
    {
        return Err("请先结束上一次任务".into());
    }
    match request {
        Request::CheckCodex => {
            if !confirm("检查本机 Codex 的安装和登录状态？仅运行帮助与登录状态命令，不发送任务。")
                || !codex_ready()
                || !live()
            {
                return Err("无法核验 Codex 登录，请检查安装和登录，或切回手动编辑。".into());
            }
            Ok(Reply {
                id: epoch,
                message: "Codex".into(),
                ended: true,
            })
        }
        Request::Repository { root } => {
            let path = if let Some(id) = root {
                project_path(&d.dir, id)?
            } else {
                rfd::FileDialog::new()
                    .set_parent(&window)
                    .set_title(crate::language::text("选择可信的 Git 主仓库"))
                    .pick_folder()
                    .ok_or("已取消选择，未创建工作树。")?
            };
            let repo =
                projects::inspect(&d.dir, &path).map_err(|_| "无法读取仓库，请重新选择。")?;
            if !live() || !path.join(".git").is_dir() || !path.join(".git/HEAD").is_file() {
                return Err("需要包含 .git 目录且已有提交的 Git 主仓库，请重新选择。".into());
            }
            let message = repo.label.clone();
            let id = scope
                .generation
                .compare_exchange(epoch, epoch + 1, Ordering::SeqCst, Ordering::SeqCst)
                .map_err(|_| "请重新选择目录")?
                + 1;
            *scope.draft.lock().map_err(|_| "请重新选择目录")? = Some(Draft {
                id,
                repo,
                root,
                parent: None,
            });
            Ok(Reply {
                id,
                message,
                ended: false,
            })
        }
        Request::Destination { selection } => {
            let mut selected = scope.draft.lock().map_err(|_| "请重新选择仓库")?;
            let draft = selected
                .as_mut()
                .filter(|s| s.id == selection && s.id == epoch)
                .ok_or("请重新选择仓库")?;
            let path = rfd::FileDialog::new()
                .set_parent(&window)
                .set_title(crate::language::text("选择仓库外的独立存放目录"))
                .pick_folder()
                .ok_or("已取消选择，未创建工作树。")?;
            let parent =
                projects::inspect(&d.dir, &path).map_err(|_| "无法使用此目录，请检查权限。")?;
            let repo = Path::new(&draft.repo.label);
            let dir = Path::new(&parent.label);
            if !live()
                || dir.starts_with(repo)
                || repo.starts_with(dir)
                || parent.id == draft.repo.id
            {
                return Err("存放目录不能和仓库相同或互相包含，请另选。".into());
            }
            book::destination(&d.dir, repo, dir)
                .map_err(|_| "请另选仓库外、有写入权限的存放目录。")?;
            let message = parent.label.clone();
            draft.id = scope
                .generation
                .compare_exchange(epoch, epoch + 1, Ordering::SeqCst, Ordering::SeqCst)
                .map_err(|_| "请重新选择目录")?
                + 1;
            draft.parent = Some(parent);
            Ok(Reply {
                id: draft.id,
                message,
                ended: false,
            })
        }
        Request::Create {
            selection,
            title,
            codex,
            once,
        } => {
            let title = title.trim();
            if title.is_empty()
                || title.chars().count() > 80
                || title.chars().any(|c| {
                    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
            {
                return Err("请填写 1 至 80 字的任务内容。".into());
            }
            let mut pending = scope.pending.lock().map_err(|_| "请稍后重试")?;
            if codex && pending.is_some() {
                return Err("已有等待执行的工具任务，请先处理或改为手动。".into());
            }
            if codex != once
                || (codex
                    && (!confirm("仅为这一次任务核验本机 Codex 登录？此时不执行任务。")
                        || !codex_ready()))
            {
                return Err("请重新核验本次工具授权或切回手动编辑。".into());
            }
            let mut selected = scope.draft.lock().map_err(|_| "请重新选择仓库")?;
            let draft = selected
                .as_ref()
                .filter(|s| s.id == selection && s.id == epoch)
                .ok_or("请重新选择仓库")?;
            let dest = draft.parent.as_ref().ok_or("请重新选择存放目录")?;
            let repo = Path::new(&draft.repo.label);
            let parent = Path::new(&dest.label);
            let changed = "目录或仓库已变化，请重新选择。";
            let _repo_pin = projects::pin(&d.dir, &draft.repo).map_err(|_| changed)?;
            let _parent_pin = projects::pin(&d.dir, dest).map_err(|_| changed)?;
            if draft
                .root
                .is_some_and(|id| project_path(&d.dir, id).as_deref() != Ok(repo))
            {
                return Err(changed.into());
            }
            book::destination(&d.dir, repo, parent)
                .map_err(|_| "请另选仓库外、有写入权限的存放目录。")?;
            if !confirm(&format!(
                "仅创建独立工作副本并保存任务？不会启动工具、提交或推送。\n{}\n{}\n{}\n{title}",
                repo.display(),
                parent.display(),
                if codex {
                    "Codex · 开始时将另行确认"
                } else {
                    "手动编辑"
                }
            )) {
                return Err("已取消，未创建工作副本。".into());
            }
            let tree = TaskTree::prepare(&d.dir, repo, parent, confirm, live).map_err(
                |_| "尚未确认创建。请检查仓库是否有提交、存放目录权限和 Git 登记，再重试。",
            )?;
            *selected = None;
            let item = book::create(&d.dir, &tree, title, codex)
                .map_err(|_| "工作副本已创建，但未能保存任务。请核对工作树，勿重复创建。")?;
            if codex && live() {
                *pending = Some((item.branch.clone(), tree));
            }
            Ok(Reply {
                id: epoch,
                message: item.branch,
                ended: true,
            })
        }
        Request::Progress {
            branch,
            updated,
            phase,
        } => {
            book::manual(&d.dir, &branch, updated, phase)
                .map_err(|_| "任务已变化，请刷新后重试。")?;
            if phase == book::Phase::Pending {
                let mut pending = scope.pending.lock().map_err(|_| "请稍后重试")?;
                if pending.as_ref().is_some_and(|(key, _)| key == &branch) {
                    *pending = None;
                }
            }
            Ok(Reply {
                id: epoch,
                message: branch,
                ended: true,
            })
        }
        Request::Execute { branch, updated } => {
            let active = || live() && d.job.lock().is_ok_and(|j| !j.delegated());
            let mut pending = scope.pending.lock().map_err(|_| "请稍后重试")?;
            if !pending.as_ref().is_some_and(|(key, _)| key == &branch)
                || !active()
                || !confirm("开始前再次核验本机 Codex 登录状态？仍需单独确认执行范围。")
                || !codex_ready()
            {
                return Err("本次授权已失效或无法核验登录，可改为手动编辑。".into());
            }
            let (_, tree) = pending.take().ok_or("授权已结束")?;
            book::execute(&d.dir, &tree, &branch, updated, confirm, active)
                .map_err(|_| "未确认执行完成。请检查工作副本，未自动重试。")?;
            Ok(Reply {
                id: epoch,
                message: branch,
                ended: true,
            })
        }
        Request::LatestCodex => {
            let message =
                TaskTree::latest_codex(&d.dir).unwrap_or_else(|_| "没有可读取的工作树回答".into());
            if !live() {
                return Err("窗口已关闭".into());
            }
            Ok(Reply {
                id: epoch,
                message,
                ended: true,
            })
        }
        Request::Install { id }
        | Request::RemoveTree { id }
        | Request::Codex { id, .. }
        | Request::Dsh { id, .. }
        | Request::Agy { id, .. }
        | Request::Grok { id, .. }
        | Request::Codebuddy { id, .. } => {
            let active = || live() && d.job.lock().is_ok_and(|j| !j.delegated());
            if id != epoch || !active() || slot.as_ref().is_none_or(|(key, _, _)| *key != id) {
                return Err("任务已变化或仍在使用".into());
            }
            let (key, task, tree) = slot.take().ok_or("任务已结束")?;
            if matches!(request, Request::RemoveTree { .. }) {
                let removed = tree
                    .remove(&d.dir, confirm, active)
                    .map_err(|_| "请核对工作树是否占用或已变化")?;
                let message = if removed {
                    "已移除独立工作树，分支保留"
                } else {
                    "已取消，工作树和分支保留"
                };
                return Ok(Reply {
                    id,
                    message: message.into(),
                    ended: true,
                });
            }
            let message = match request {
                Request::Codex { prompt, .. } => tree
                    .codex(&d.dir, &prompt, confirm, active)
                    .map_err(|_| "调用未确认，请核对本机工作树")?,
                Request::Dsh { prompt, .. } => tree
                    .dsh(&d.dir, &prompt, confirm, active)
                    .map_err(|_| "调用未确认，请核对本机工作树")?,
                Request::Agy { prompt, .. } => tree
                    .agy(&d.dir, &prompt, confirm, active)
                    .map_err(|_| "调用未确认，请核对本机工作树")?,
                Request::Grok { prompt, .. } => tree
                    .grok(&d.dir, &prompt, confirm, active)
                    .map_err(|_| "调用未确认，请核对本机工作树")?,
                Request::Codebuddy { prompt, .. } => tree
                    .codebuddy(&d.dir, &prompt, confirm, active)
                    .map_err(|_| "调用未确认，请核对本机工作树")?,
                _ => tree
                    .install(confirm, active)
                    .map_err(|_| "依赖安装未确认")?,
            };
            if task && active() {
                *slot = Some((key, task, tree))
            }
            Ok(Reply {
                id,
                message,
                ended: !task,
            })
        }
        Request::ReviewStale => {
            if slot.is_some() {
                return Err("请先结束上一次任务".into());
            }
            let repo = rfd::FileDialog::new()
                .set_parent(&window)
                .set_title(crate::language::text("选择可信的 Git 主仓库核对失效登记"))
                .pick_folder()
                .ok_or("已取消")?;
            let active = || live() && d.job.lock().is_ok_and(|j| !j.delegated());
            if !active()
                || !confirm(&format!(
                    "检查 {} 的工作树登记？仅处理同卷、父目录可访问、登记超过七天且目录缺失的候选。逐一确认。",
                    repo.display()
                ))
            {
                return Err("已取消".into());
            }
            let count = wumode_core::edits::task::stale::review(&d.dir, &repo, active, confirm)
                .map_err(|_| "登记变化或无法核对，请检查备份")?;
            Ok(Reply {
                id: epoch,
                message: format!("已移出 {count} 条登记，保留分支和登记备份"),
                ended: true,
            })
        }
        Request::Choose { root } => {
            if slot.as_ref().is_some_and(|(key, _, _)| *key == epoch) {
                return Err("请先结束上一次任务".into());
            }
            *slot = None;
            let mut selected = scope.selection.lock().map_err(|_| "请重新选择目录")?;
            *selected = None;
            let repo = if let Some(id) = root {
                project_path(&d.dir, id)?
            } else {
                rfd::FileDialog::new()
                    .set_parent(&window)
                    .set_title(crate::language::text("选择可信的 Git 主仓库"))
                    .pick_folder()
                    .ok_or("已取消选择，未创建工作树。")?
            };
            if !live() || !repo.join(".git").is_dir() {
                return Err("需要包含 .git 目录且已有提交的 Git 主仓库，请重新选择。".into());
            }
            let parent = rfd::FileDialog::new()
                .set_parent(&window)
                .set_title(crate::language::text(
                    "选择存放目录。仓内仅支持 .wumode/worktrees，专用于委托建树",
                ))
                .pick_folder()
                .ok_or("已取消选择，未创建工作树。")?;
            if !live() {
                return Err("授权已结束".into());
            }
            let id = scope
                .generation
                .compare_exchange(epoch, epoch + 1, Ordering::SeqCst, Ordering::SeqCst)
                .map_err(|_| "请重新选择目录")?
                + 1;
            let message = format!("{}\n→ {}\\task-…", repo.display(), parent.display());
            *selected = Some(Selection {
                id,
                repo,
                parent,
                root,
            });
            Ok(Reply {
                id,
                message,
                ended: false,
            })
        }
        Request::Begin { task, selection } => {
            if slot.is_some() || selection != epoch {
                return Err("请重新选择目录".into());
            }
            let Selection {
                repo, parent, root, ..
            } = scope
                .selection
                .lock()
                .map_err(|_| "请重新选择目录")?
                .take()
                .filter(|s| s.id == epoch)
                .ok_or("请重新选择目录")?;
            if let Some(id) = root
                && project_path(&d.dir, id)? != repo
            {
                return Err("请重新选择目录".into());
            }
            if parent == repo.join(".wumode").join("worktrees")
                || parent == repo.join(".witchup").join("worktrees")
            {
                if !confirm(&format!(
                    "仅在以下仓内目录创建独立受托工作树并记录归属？本次不授权编辑或删除。\n{}",
                    parent.display()
                )) {
                    return Err("已取消".into());
                }
                let path = TaskTree::prepare_delegated(&d.dir, &repo, confirm, live)
                    .map_err(|_| "建树或归属核验未完成，已保留现有目录和分支")?;
                return Ok(Reply {
                    id: epoch,
                    message: format!(
                        "已创建 {}。仅在后续委托和交付均核实后才可清理",
                        path.display()
                    ),
                    ended: true,
                });
            }
            let policy = if task {
                "本次任务期间允许，最长 15 分钟"
            } else {
                "仅允许一次文件操作"
            };
            if !confirm(&format!(
                "允许检查可信本机仓库和建立独立工作树？\n{}\n{}\n{policy}。仅限此窗口和新树。模型调用、安装和手动编辑另行确认。",
                repo.display(),
                parent.display()
            )) {
                return Err("已拒绝".into());
            }
            let tree = TaskTree::prepare(&d.dir, &repo, &parent, confirm, live).map_err(
                |_| "建树未确认。请检查仓库、目录权限和 Git 登记。已建立的分支和目录会保留。",
            )?;
            let message = format!("{} · {policy}", tree.path().display());
            let id = scope
                .generation
                .compare_exchange(epoch, epoch + 1, Ordering::SeqCst, Ordering::SeqCst)
                .map_err(|_| "已取消，检查 Git 登记")?
                + 1;
            *slot = Some((id, task, tree));
            Ok(Reply {
                id,
                message,
                ended: false,
            })
        }
        Request::Edit {
            id,
            name,
            action,
            text,
            source,
        } => {
            if id != epoch {
                return Err("旧任务已失效".into());
            }
            let (key, task, tree) = slot.take().ok_or("任务已结束")?;
            if key != id {
                return Err("任务已变化".into());
            }
            let origin = || -> Result<String, String> {
                let Some(cursor) = source else {
                    return Ok(String::new());
                };
                if action == "remove" || text.is_empty() || text.len() > 65536 {
                    return Err("不能引用此结果".into());
                }
                let saved = wumode_core::tools::proposal::selected(&d.dir, cursor)
                    .map_err(|_| "结果不可用")?;
                if saved.pending || saved.answer != text || saved.cursor != cursor {
                    return Err("结果已变化或回执尚未送达".into());
                }
                Ok(format!(
                    "仅将 {} 已完成的回答作为文本，不继承原任务权限。\n项目 {}\n工单 {}\n请求 {}\n",
                    saved.tool, saved.project, saved.ticket, saved.request
                ))
            };
            let label = origin()?;
            let approve = |msg: &str| {
                confirm(&format!("{label}{msg}")) && origin().is_ok_and(|new| new == label)
            };
            let result = tree.edit(&d.dir, &name, &action, &text, approve, live);
            if task && live() {
                *slot = Some((key, task, tree))
            }
            let message = result
                .map_err(|_| "操作未确认。请检查路径、内容、权限、工作树或备份，勿自动重试。")?;
            Ok(Reply {
                id,
                message,
                ended: !task,
            })
        }
    }
}
