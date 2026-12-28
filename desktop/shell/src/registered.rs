use super::*;
use serde_json::{Value, json};
use std::path::Path;
use wumode_core::{
    review::{ManualCheckout, registrations},
    worktrees::{self, patrol::review::workspace::projects},
};

#[derive(serde::Deserialize)]
pub struct Request {
    project: Option<String>,
    catalog: Option<(i64, usize)>,
    action: String,
    rows: Vec<(String, String, String)>,
}

fn norm(s: &str) -> String {
    s.replace('/', "\\").to_lowercase()
}

#[tauri::command]
pub async fn registered_action(
    state: State<'_, Arc<Desktop>>,
    index: State<'_, Arc<choices::Index>>,
    window: tauri::WebviewWindow,
    request: Request,
    progress: Option<tauri::ipc::JavaScriptChannelId>,
) -> Result<Value, String> {
    let progress = progress.map(|id| id.channel_on(window.as_ref().clone()));
    let d = state.inner().clone();
    let cache = index.inner().clone();
    tauri::async_runtime::spawn_blocking(move || execute(d, cache, window, request, progress))
        .await
        .map_err(|_| "操作中断")?
}

pub(super) fn available(path: &str) -> bool {
    wumode_core::discovery::open_local_folder(Path::new(path), |_| Ok(())).is_ok()
}

pub(super) fn describe(state: &Path, root: &Path, list: &[(String, String, bool)]) -> Value {
    let facts = worktrees::branch_facts(root);
    let status: Vec<_> = list.iter().map(|(p, _, _)| available(p)).collect();
    let missing = if status.iter().any(|ok| !*ok) {
        wumode_core::edits::task::stale::missing(state, root, &facts)
    } else {
        vec![]
    };
    json!(
        list.iter()
            .enumerate()
            .map(|(i, (p, b, l))| json!([
                p,
                b,
                l,
                facts.get(b),
                status[i],
                i != 0 && !*l && !status[i] && missing.contains(&norm(p))
            ]))
            .collect::<Vec<_>>()
    )
}

fn execute(
    d: Arc<Desktop>,
    cache: Arc<choices::Index>,
    window: tauri::WebviewWindow,
    request: Request,
    progress: Option<tauri::ipc::Channel<(usize, usize, String)>>,
) -> Result<Value, String> {
    let workspace = window.label() == "worktrees";
    let generation = d.app_generation.load(std::sync::atomic::Ordering::Acquire);
    let live = || {
        generation == d.app_generation.load(std::sync::atomic::Ordering::Acquire)
            && if workspace {
                worktree_patrol::workspace_live(&d, &|| {
                    product_enabled() && window.is_visible().unwrap_or(false)
                })
            } else {
                cleanup::check(&window, &d)
            }
    };
    if !live() {
        return Err("窗口或任务暂不可用".to_owned());
    }
    let repo = if workspace {
        let id = request.project.ok_or("请选择项目")?;
        projects::list(&d.dir)
            .map_err(|_| "项目不可用")?
            .into_iter()
            .find(|p| p["id"] == id && !p["identity"].is_null())
            .and_then(|p| p["repo"].as_str().map(str::to_owned))
            .ok_or("项目已变化")?
    } else {
        let (id, pos) = request.catalog.ok_or("盘点已变化")?;
        cache
            .lock()
            .map_err(|_| "目录不可用")?
            .as_ref()
            .filter(|(k, _)| *k == id)
            .and_then(|(_, c)| c.groups.get(pos))
            .filter(|g| g.marker == "Git 仓库")
            .ok_or("请重新读取目录")?
            .path
            .clone()
    };
    let root = Path::new(&repo);
    let list = registrations(root).map_err(|_| "无法读取本地 Git 登记")?;
    if request.action == "facts" && workspace {
        return Ok(describe(&d.dir, root, &list));
    }
    if request.action == "retire" {
        let _session = d.cleanup.try_lock().map_err(|_| "其他清理正在运行")?;
        let _guard = d
            .candidates
            .try_lock()
            .map_err(|_| "工作区正在处理其他任务")?;
        return wumode_core::edits::task::stale::selected(
            &d.dir,
            root,
            &request.rows,
            live,
            |prompt| cleanup::confirm_action(&window, prompt, "清理失效登记"),
        )
        .map(|done| json!(done))
        .map_err(|_| "登记或目录状态已变化，请刷新后核对。".into());
    }
    let rows = request.rows;
    if rows.is_empty() || rows.len() > 20 {
        return Err("每批最多选择 20 项".into());
    }
    let locate = |path: &str| {
        list.iter()
            .enumerate()
            .find(|(_, r)| norm(&r.0) == norm(path))
    };
    if request.action == "open" && rows.len() == 1 {
        let (_, row) = locate(&rows[0].0).ok_or("登记已变化")?;
        let path = Path::new(&row.0);
        if !live() {
            return Err("目录已移动或无法访问".into());
        }
        wumode_core::discovery::open_local_folder(path, vault::open_directory)
            .map_err(|_| "无法打开文件夹")?;
        return Ok(Value::Null);
    }
    if request.action != "delete" {
        return Err("未知操作".into());
    }
    let _session = d.cleanup.try_lock().map_err(|_| "其他清理正在运行")?;
    let _guard = d
        .candidates
        .try_lock()
        .map_err(|_| "工作区正在处理其他任务")?;
    let mut scopes = vec![];
    for choice in wumode_core::saved::list(&d.dir).map_err(|_| "无法核对常用目录")? {
        let mut path = PathBuf::new();
        if let Ok(pin) = wumode_core::saved::authorize(&d.dir, choice.id, false, |root| {
            path = root.into();
            true
        }) {
            scopes.push((path.canonicalize().map_err(|_| "常用目录已变化")?, pin));
        }
    }
    let mut plans = vec![];
    let mut failures: Vec<(&String, String)> = vec![];
    let mut done = vec![];
    let facts = worktrees::branch_facts(root);
    for (i, (p, b, h)) in rows.iter().enumerate() {
        if !live() {
            return Err("未开始删除，窗口已关闭或任务暂停".into());
        }
        if let Some(ch) = &progress {
            let _ = ch.send((i + 1, rows.len(), format!("准备删除 · {b}")));
        }
        let prepare = || -> Result<ManualCheckout, String> {
            if !locate(p).is_some_and(|(i, r)| i != 0 && !r.2 && r.1 == *b) {
                return Err("工作树已锁定或登记已变化，请刷新列表".into());
            }
            if rows[..i].iter().any(|r| norm(&r.0) == norm(p)) {
                return Err("本批已包含该目录".into());
            }
            let dir = Path::new(p)
                .canonicalize()
                .map_err(|_| "目录已移动或无法读取，请刷新列表")?;
            if std::env::current_exe().and_then(|exe|exe.canonicalize()).is_ok_and(|exe|exe.starts_with(&dir)){
                return Err("当前 Deck 正从该目录运行，请切换到其他安装位置再删除".into());
            }
            if scopes.iter().any(|(root, _)| root.starts_with(&dir)) {
                return Err("请先将该目录或其子目录移出常用目录".into());
            }
            if workspace && !scopes.iter().any(|(root, _)| dir.starts_with(root)) {
                return Err("请先将所在目录加入工作区授权范围".into());
            }
            ManualCheckout::preview(&d.dir, root, Path::new(p), b, h).map_err(|e| e.to_string())
        };
        match prepare() {
            Ok(plan) => plans.push((p, b, plan)),
            Err(why) => failures.push((p, why)),
        }
    }
    if plans.is_empty() {
        return Ok(json!({"done":[],"failures":failures}));
    }
    let mut prompt = format!(
        "永久删除 {} 个工作树和对应登记？\n保留分支。目录内的未提交修改、未跟踪文件和缓存将一起删除，无法恢复。",
        plans.len()
    );
    if !failures.is_empty() {
        prompt.push_str(&format!("\n另有 {} 项无法删除，将跳过。", failures.len()))
    }
    for (i, (p, b, plan)) in plans.iter().enumerate() {
        let changed = if plan.changes > 0 {
            " · 含本地文件或改动"
        } else {
            ""
        };
        let merged = if facts[b.as_str()]["merged"] == true {
            ""
        } else {
            " · 未确认合并"
        };
        let line = format!("\n\n{b}{merged}{changed}\n{p}");
        if prompt.encode_utf16().count() + line.encode_utf16().count() > 1650 {
            prompt.push_str(&format!("\n另有 {} 项，详见勾选列表。", plans.len() - i));
            break;
        }
        prompt.push_str(&line);
    }
    if !live() || !cleanup::confirm_action(&window, &prompt, "永久删除所选工作树") {
        return Ok(Value::Null);
    }
    let total = plans.len();
    for (i, (p, b, plan)) in plans.into_iter().enumerate() {
        if let Some(ch) = &progress {
            let _ = ch.send((i + 1, total, format!("正在删除 · {b}")));
        }
        match plan.remove(&d.dir, &live) {
            Ok(()) => done.push(p),
            Err(e) => failures.push((p, e.to_string())),
        }
    }
    Ok(json!({"done":done,"failures":failures}))
}
