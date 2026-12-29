use super::*;
use serde_json::Value;
use wumode_core::overview as sources;
pub mod decisions;
pub(super) use decisions::update_decision;
include!(concat!(env!("OUT_DIR"), "/github_cli.rs"));

fn active(d: &Desktop) -> bool {
    product_enabled() && d.job.lock().is_ok_and(|j| !j.quitting && !j.paused)
}

pub(super) fn read(d: &Desktop, source: &str) -> Result<Value, String> {
    read_scope(d, source, None)
}

fn read_scope(d: &Desktop, source: &str, project: Option<&str>) -> Result<Value, String> {
    if !active(d) {
        return Err("应用已暂停".into());
    }
    let mut data = match source {
        "trees" => sources::trees::query(&d.dir)?,
        "pulls" => match project {
            Some(key) => sources::pulls::query_project(&d.dir, GH_PIN, key)?,
            None => sources::pulls::query(&d.dir, GH_PIN)?,
        },
        "pulls_shared" => sources::pulls::query_shared(&d.dir, GH_PIN)?,
        "sessions" | "hub" => sources::sessions::query(&d.dir, source == "hub")?,
        _ => return Err("未知来源".into()),
    };
    if !active(d) {
        return Err("查询已中断".into());
    }
    let origin = if source == "hub" { "sessions" } else { source };
    if sources::annotate(&d.dir, origin, &mut data).is_err() {
        data["markersUnavailable"] = true.into();
    }
    data["fetchedAt"] = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .into();
    let fetched = data["fetchedAt"].as_u64().unwrap_or_default();
    if sources::decisions::attach(&d.dir, source, &mut data, fetched).is_err() {
        data["decisionsUnavailable"] = true.into();
    }
    active(d).then_some(data).ok_or_else(|| "查询已中断".into())
}

fn visible(w: &tauri::WebviewWindow) -> bool {
    product_enabled() && w.label() == "worktrees" && w.is_visible().unwrap_or(false)
}

fn home_visible(w: &tauri::WebviewWindow) -> bool {
    visible(w) || (product_enabled() && require_main(w).is_ok())
}

// The landing page only needs a compact journal. Leave detailed session
// records, paths, prompts, and usage attribution in the workspace window.
fn home_summary(mut data: Value) -> Value {
    if let Some(obj) = data.as_object_mut() {
        obj.retain(|key, _| matches!(key.as_str(),
            "scope" | "events" | "registrations" | "fetchedAt" | "items" | "partial" | "decisions" |
            "decisionsUnavailable" | "markersUnavailable" | "hub" | "notice" | "login" | "shared"));
    }
    if let Some(registrations) = data.get_mut("registrations").and_then(Value::as_array_mut) {
        for item in registrations {
            if let Some(fields) = item.as_object_mut() {
                fields.retain(|k,_| matches!(k.as_str(), "key"|"name"|"tree"));
            }
        }
    }
    if let Some(rows) = data["items"].as_array_mut() {
        for row in rows {
            if let Some(fields) = row.as_object_mut() {
                if fields.get("error").is_some_and(|v| !v.is_null() && v != "") {
                    fields.insert("tree_unverified".into(), Value::Bool(true));
                }
                fields.retain(|k, _| matches!(k.as_str(),
                    "tree_unverified" | "repoId" |
                    "id" | "ref" | "project" | "repo" | "branch" | "agent" | "state" |
                    "time" | "contact" | "key" | "title" | "number" | "requested" | "bot"));
            }
        }
    }
    data
}

#[test]
fn home_omits_raw_task_and_file_details() {
    let v = home_summary(serde_json::json!({"scope":"local","private":"hidden","items":[
        {"ref":"abc","path":"private","usage":{"meter":"private"},"state":"running"}
    ]}));
    assert_eq!(v, serde_json::json!({"scope":"local","items":[{"ref":"abc","state":"running"}]}));
}

#[tauri::command]
pub fn workspace_layout(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    update: Option<sources::layout::Update>,
) -> Result<Value, String> {
    if !home_visible(&window) || !active(&state) {
        return Err("工作区窗口不可用".into());
    }
    sources::layout::access(&state.dir, update).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn workspace_read(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    source: String,
    project: Option<String>,
) -> Result<Value, String> {
    if !home_visible(&window) {
        return Err("工作区窗口不可用".into());
    }
    let d = state.inner().clone();
    if project.as_ref().is_some_and(|key| {
        source != "pulls" || key.len() > 512 || key.is_empty() || !visible(&window)
    }) {
        return Err("请核对工作区项目".into());
    }
    let data = tauri::async_runtime::spawn_blocking(move || read_scope(&d, &source, project.as_deref()))
        .await
        .map_err(|_| "查询中断")??;
    home_visible(&window)
        .then(|| if window.label() == "main" { home_summary(data) } else { data })
        .ok_or_else(|| "窗口已关闭".into())
}

#[tauri::command]
pub async fn workspace_viewed(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    mask: u8,
    tokens: Vec<String>,
) -> Result<(), ()> {
    if !home_visible(&window) || !window.is_focused().unwrap_or(false) {
        return Err(());
    }
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if !active(&d) || !home_visible(&window) || !window.is_focused().unwrap_or(false) {
            return Err(());
        }
        sources::viewed(&d.dir, mask, &tokens).map_err(|_| ())
    })
    .await
    .map_err(|_| ())?
}

#[tauri::command]
pub fn workspace_open_pr(window: tauri::WebviewWindow, url: String) -> Result<(), ()> {
    if !visible(&window) || !sources::github_pr(&url) {
        return Err(());
    }
    open_verified(&url)
}

#[tauri::command]
pub async fn workspace_board(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    scope: String,
    project: String,
    ticket: String,
) -> Result<(), ()> {
    let desktop = state.inner().clone();
    if !visible(&window) || !active(&desktop) {
        return Err(());
    }
    let dir = desktop.dir.clone();
    let url = tauri::async_runtime::spawn_blocking(move || {
        sources::sessions::board(&dir, &scope, &project, &ticket)
    })
    .await
    .map_err(|_| ())?
    .ok_or(())?;
    if !visible(&window) || !active(&desktop) {
        return Err(());
    }
    open_verified(&url)
}

pub(super) fn open_verified(url: &str) -> Result<(), ()> {
    let target: Vec<u16> = url.encode_utf16().chain([0]).collect();
    let result = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            windows_sys::w!("open"),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if (result as isize) <= 32 {
        return Err(());
    }
    Ok(())
}

// Only the latest navigation is consumed, even if a window is still starting.
// Never put project or session identifiers in the URL or in persistent storage.
static DESTINATION: std::sync::Mutex<Option<serde_json::Value>> = std::sync::Mutex::new(None);
pub(super) fn set_destination(value: Option<&String>) -> Result<(), String> {
    let target = match value {
        Some(text) if text.len() <= 8192 => {
            let item: serde_json::Value = serde_json::from_str(text).map_err(|_| "无效入口")?;
            if !matches!(item["page"].as_str(), Some("trees"|"sessions"|"pulls"|"usage"|"budget"|"repeat"|"workspaces"|"overview"|"cache"|"appdata"|"automation")) {
                return Err("无效入口".into());
            }
            Some(item)
        },
        Some(_) => return Err("无效入口".into()),
        None => None,
    };
    *DESTINATION.lock().map_err(|_| "无法切换工作区")? = target;
    Ok(())
}

#[tauri::command]
pub fn deck_destination(window: tauri::WebviewWindow) -> Result<Option<serde_json::Value>, ()> {
    if !visible(&window) { return Err(()); }
    Ok(DESTINATION.lock().map_err(|_| ())?.take())
}

#[tauri::command]
pub fn deck_main(window: tauri::WebviewWindow, target: serde_json::Value) -> Result<(), ()> {
    if visible(&window) && target["page"] == "return" {
        // Only resume the source window. A fresh route would erase its scroll,
        // directory filter and currently focused project.
        show(window.app_handle());
        return Ok(());
    }
    if !visible(&window) || !matches!(target["page"].as_str(),
        Some("home"|"all"|"register"|"layout"|"model"|"check"|"update"|"waza"|"docker"|"storage"|"scan"|"dupes"|"scanHistory"|"projects"|"new-task"|"tasks"|"tools"|"library"|"workflow"|"terminal"|"quota"|
             "monitor"|"processes"|"resident"|"files"|"cleanup"|"history"|"report"|"policies"|
             "protection"|"restore"|"ticket-review"|"external-index"|"device"|"settings"|"inbox"|"hub")) {
        return Err(());
    }
    let payload = serde_json::to_string(&target).map_err(|_| ())?;
    if payload.len() > 8192 { return Err(()); }
    let app = window.app_handle();
    let main = app.get_webview_window("main").ok_or(())?;
    show(app);
    main.eval(format!(
        "window.dispatchEvent(new CustomEvent('deck-go',{{detail:{payload}}}))"
    )).map_err(|_| ())
}

#[tauri::command]
pub fn workspace_task(window: tauri::WebviewWindow, request: String) -> Result<(), ()> {
    if !visible(&window) {
        return Err(());
    }
    show_request(&window, &request)
}

fn show_request(window: &tauri::WebviewWindow, request: &str) -> Result<(), ()> {
    if request.len() > 128
        || !request
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_:.".contains(&b))
    {
        return Err(());
    }
    let app = window.app_handle();
    let main = app.get_webview_window("main").ok_or(())?;
    show(app);
    let id = serde_json::to_string(&request).map_err(|_| ())?;
    main.eval(format!(
        "window.dispatchEvent(new CustomEvent('wumode-show-task',{{detail:{id}}}))"
    ))
    .map_err(|_| ())
}
