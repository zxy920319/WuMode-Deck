use super::*;
use serde_json::Value;
use wumode_core::model_settings::assistant::projects::{self, Query};
include!(concat!(env!("OUT_DIR"), "/github_cli.rs"));

#[tauri::command]
pub async fn project_browser(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    query: Query,
    pick: bool,
    open: Option<String>,
) -> Result<Value, ()> {
    let visible = move || {
        window.label() == "main" && window.is_visible().unwrap_or(false) && product_enabled()
    };
    let board = open.as_deref() == Some("board");
    if board && (pick || query.device.is_none() || query.project.is_none() || query.choice.is_some()
        || query.task.is_some() || query.check.is_some() || query.locate) {
        return Err(());
    }
    if !visible() || (!board && open.is_some() && (pick || query.task.is_none() || query.check.is_none())) {
        return Err(());
    }
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = d.tree_query.try_lock().map_err(|_| ())?;
        if board {
            let mut list = query;
            let project = list.project.take().ok_or(())?;
            let result = projects::read(&d.dir, list, None, None).map_err(|_| ())?;
            if !visible() || !result["projects"].as_array().is_some_and(|ids| ids.iter().any(|id| id == &project)) {
                return Ok(result);
            }
            let origin = result["origin"].as_str().ok_or(())?;
            crate::overview::open_verified(&format!("{origin}/app/#board?project={project}"))?;
            return Ok(result);
        }
        let picked = if pick {
            if query.choice.is_some() || query.project.is_none() {
                return Err(());
            }
            let Some(p) = rfd::FileDialog::new()
                .set_title(crate::language::text("选择当前项目的仓库或工作树"))
                .pick_folder()
            else {
                return Ok(Value::Null);
            };
            Some(p)
        } else {
            None
        };
        if !visible() {
            return Err(());
        }
        let result = projects::read(&d.dir, query, GH_PIN, picked).map_err(|_| ())?;
        if let Some(expected) = open {
            let task = &result["task"];
            if visible()
                && matches!(expected.as_str(), "checked" | "confirm")
                && task["state"] == expected
            {
                crate::overview::open_verified(task["url"].as_str().ok_or(())?)?;
            }
        }
        visible().then_some(result).ok_or(())
    })
    .await
    .map_err(|_| ())?
}
pub fn cli() -> i32 {
    use std::io::Read;
    let read = || -> wumode_core::Result<Value> {
        let mut bytes = Vec::new();
        std::io::stdin().take(4097).read_to_end(&mut bytes)?;
        if bytes.len() > 4096 {
            return Err("oversized".into());
        }
        let q: Query = serde_json::from_slice(&bytes)?;
        if q.choice.is_some() {
            return Err("read only".into());
        }
        let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("profile")?)
            .join("app.wumode.desktop.preview");
        projects::read(&dir, q, GH_PIN, None)
    };
    match read() {
        Ok(v) => {
            println!("{v}");
            0
        }
        Err(_) => {
            println!("{}", serde_json::json!({"state":"unavailable"}));
            45
        }
    }
}

pub(super) fn verified_project_directory(dir: &std::path::Path, project: &str) -> Result<std::path::PathBuf, &'static str> {
    let v = projects::read(dir, Query { project: Some(project.into()), ..Default::default() }, GH_PIN, None)
        .map_err(|_| "project")?;
    if v["summary"]["project_id"] != project || v["match"] != "verified" {
        return Err("project");
    }
    v["directory"].as_str().map(std::path::PathBuf::from).ok_or("repository")
}
