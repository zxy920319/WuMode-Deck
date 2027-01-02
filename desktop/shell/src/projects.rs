use super::*;
use wumode_core::{
    projects::{self, Query, Revision},
    saved,
};
#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind", deny_unknown_fields)]
pub enum Action {
    List,
    Home,
    Browse,
    Discovered {
        owner: [u8; 16],
        scan: i64,
        position: usize,
        name: Option<String>,
    },
    Register {
        name: String,
        root: [u8; 16],
        rev: Option<Revision>,
        #[serde(default)]
        scoped: bool,
    },
    Pick,
    Archive {
        rev: Revision,
    },
    Search {
        query: Query,
    },
}
#[derive(Serialize)]
pub struct View {
    items: Vec<projects::Project>,
    candidate: Option<String>,
    tasks: Option<Vec<wumode_core::edits::task::book::Task>>,
    choices: Vec<saved::Choice>,
    page: Option<projects::Page>,
    picked: Option<[u8; 16]>,
}
#[tauri::command]
pub async fn project_index(
    state: State<'_, Arc<Desktop>>,
    index: State<'_, Arc<choices::Index>>,
    window: tauri::WebviewWindow,
    action: Action,
) -> Result<View, String> {
    let d = state.inner().clone();
    let cache = index.inner().clone();
    tauri::async_runtime::spawn_blocking(move || run(&window, &d, &cache, action))
        .await
        .map_err(|_| "操作中断")?
}
fn run(w: &tauri::WebviewWindow, d: &Desktop, cache: &choices::Index, action: Action) -> Result<View, String> {
    let _guard = d.candidates.try_lock().map_err(|_| "请稍后重试")?;
    let visible =
        || crate::product_enabled() && w.label() == "main" && w.is_visible().unwrap_or(false);
    if !visible() {
        return Err("窗口不可用".into());
    }
    let ask = |op: &str, name: &str, path: &str| {
        visible()
            && cleanup::confirm_action(w, &format!("{op}\n{name}\n{path}"), "确认本机项目操作")
            && visible()
    };
    let mut page = None;
    let mut picked = None;
    let dir = &d.dir;
    let mut candidate = None;
    let mut tasks = None;
    match action {
        Action::List => {}
        Action::Home => {
            tasks = Some(
                wumode_core::edits::task::book::list(dir)
                    .map_err(|_| "无法读取本机任务，请重试。")?,
            );
        }
        Action::Discovered { owner, scan, position, name } => {
            // Resolve the original index, never a path supplied by the WebView.
            let snapshot = cache.lock().map_err(|_| "请刷新分类")?
                .as_ref().filter(|(id, _)| *id == scan)
                .ok_or("请刷新扫描结果")?.1.clone();
            let group = snapshot.groups.get(position)
                .filter(|g| g.kind == "projects" && !g.marker.contains("受保护"))
                .ok_or("项目候选不可用")?;
            let path = std::path::Path::new(&group.path);
            let mut parent = std::path::PathBuf::new();
            let _pin = saved::authorize(dir, owner, false, |p| {
                parent = p.into();
                path.starts_with(&parent) && visible()
            }).map_err(|_| "所属目录已移除、离线或发生变化，请刷新常用目录")?;
            if let Some(name) = name {
                let entry = projects::inspect(dir, path).map_err(|_| directory_error(path))?;
                let item = projects::register(dir, &entry, &name, |n, p| {
                    ask("仅登记项目位置？不会扫描、创建工作区或绑定 Hub。", n, p)
                        && saved::authorize(dir, owner, false, |current| std::path::Path::new(current) == parent).is_ok()
                }).map_err(|e| match e.to_string().as_str() {
                    "declined" => "未登记项目。",
                    "path conflict" => "此目录已经登记，请刷新列表。",
                    "name conflict" => "项目名称已存在，请更换名称。",
                    _ => "请核对项目名称、位置与访问权限。",
                })?;
                picked = Some(item.root);
            } else {
                wumode_core::discovery::open_local_folder(path, |folder| {
                    if !visible() { return Err("hidden".into()); }
                    crate::vault::open_directory(folder)
                }).map_err(|_| "无法定位项目目录")?;
            }
        }
        Action::Browse => {
            let path = rfd::FileDialog::new()
                .set_parent(w)
                .set_title(crate::language::text("选择本机项目目录"))
                .pick_folder()
                .ok_or("已取消选择，未登记项目。")?;
            let entry = projects::inspect(dir, &path).map_err(|_| directory_error(&path))?;
            picked = Some(entry.id);
            candidate = Some(entry.label.clone());
            *d.local_task
                .candidate
                .lock()
                .map_err(|_| "请重新选择目录")? = Some(entry);
        }
        Action::Register {
            name,
            root,
            rev: None,
            scoped: false,
        } => {
            let mut selected = d
                .local_task
                .candidate
                .lock()
                .map_err(|_| "请重新选择目录")?;
            let saved;
            let chosen = if let Some(item) = selected.as_ref().filter(|s| s.id == root) {
                item
            } else {
                let mut path = std::path::PathBuf::new();
                saved::authorize(dir, root, false, |p| {
                    path = p.into();
                    true
                })
                .map_err(|_| "目录已变更或无权访问，请重新选择。")?;
                saved = projects::inspect(dir, &path).map_err(|_| directory_error(&path))?;
                &saved
            };
            let item = projects::register(dir, chosen, &name, |n, p| {
                ask("仅保存项目名称和位置？不扫描、不改动原文件。", n, p)
            })
            .map_err(|e| match e.to_string().as_str() {
                "name" => "名称需要 1 至 60 个可见字符。",
                "declined" => "已取消登记，原项目未更改。",
                "name conflict" => "项目名称已存在，请更换名称。",
                "path conflict" => "此目录已登记，请选择其他目录。",
                "limit" => "本机项目已达上限。",
                _ => "目录已变更或无权访问，请重新选择。",
            })?;
            picked = Some(item.root);
            *selected = None;
        }
        Action::Pick => {
            let path = rfd::FileDialog::new()
                .set_parent(w)
                .set_title(crate::language::text("选择本机项目目录"))
                .pick_folder()
                .ok_or("已取消选择，未登记项目。")?;
            let label = path
                .to_str()
                .filter(|s| !s.chars().any(char::is_control))
                .ok_or("目录名称无效")?;
            if !ask(
                "保存为常用目录？不扫描文件。下一步单独保存本机项目。",
                "",
                label,
            ) {
                return Err("已取消选择，未登记项目。".into());
            }
            picked = Some(saved::remember(dir, &path).map_err(|_| directory_error(&path))?);
        }
        Action::Register { scoped: false, .. } => return Err("请重新选择目录".into()),
        Action::Register {
            rev,
            name,
            root,
            scoped: true,
        } => {
            let path = saved::path(dir, root).map_err(|_| "登记已失效，请重新选择目录。")?;
            let mut declined = false;
            projects::update(dir, rev, Some((name, root)), |n, p| {
                declined = !ask("保存此项目登记？不自动授予文件权限。", n, p);
                !declined
            })
            .map_err(|e| match e.to_string().as_str() {
                _ if declined => "已取消登记，原项目未更改。",
                "conflict" => "此目录和项目名称已登记，请选择原项目。",
                "name" => "请使用字母、数字、汉字、空格或 ._- 命名项目，首尾不留空格。",
                "root changed" => "目录已移动或被替换，请重新选择。",
                "limit" | "registration limit" | "stale registration" => {
                    "未登记，请检查名称、版本与所选目录"
                }
                _ => directory_error(&path),
            })?;
        }
        Action::Archive { rev } => {
            projects::update(dir, Some(rev), None, |n, p| ask("归档项目？", n, p))
                .map_err(|_| "未归档，请刷新并核对版本")?;
        }
        Action::Search { query } => {
            page = Some(
                projects::query(dir, query, |n, p| {
                    ask("仅本次查询此目录的文件索引与差量？", n, p)
                })
                .map_err(|_| "未授权或当前快照与项目范围不一致")?,
            );
        }
    }
    let items = projects::list(dir).map_err(|_| "读取登记失败")?;
    let choices = saved::list(dir).map_err(|_| "读取目录失败")?;
    if !visible() {
        return Err("窗口不可用".into());
    }
    Ok(View {
        items,
        candidate,
        tasks,
        choices,
        page,
        picked,
    })
}

fn directory_error(path: &std::path::Path) -> &'static str {
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "目录已移动或被替换，请重新选择。",
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            "无权访问此目录，请检查权限或选择其他目录。"
        }
        _ => "目录无法核实，请检查访问权限、保护范围和常用目录上限。",
    }
}
