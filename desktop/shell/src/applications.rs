use super::*;
use wumode_core::cache;

fn visible(w: &tauri::WebviewWindow, d: &Desktop) -> bool {
    w.label() == "main"
        && w.is_visible().unwrap_or(false)
        && d.job.lock().is_ok_and(|j| !j.paused && !j.quitting)
}
fn cache_error(err: impl std::fmt::Display) -> &'static str {
    match err.to_string().as_str() {
        "redirected" => "redirected",
        "changed" => "changed",
        "incomplete preview" => "partial",
        "no pip" | "missing cli" => "missing",
        _ => "unavailable",
    }
}

#[tauri::command]
pub async fn cache_apply(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    kind: cache::Kind,
) -> Result<Option<cache::Receipt>, &'static str> {
    let d = Arc::clone(state.inner());
    let generation = d.app_generation.load(std::sync::atomic::Ordering::Acquire);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = d.candidates.try_lock().map_err(|_| "unavailable")?;
        let live = || {
            generation == d.app_generation.load(std::sync::atomic::Ordering::Acquire)
                && visible(&window, &d)
                && d.job.lock().is_ok_and(|j| !j.delegated())
        };
        let image = worker_image().map_err(|_| "unavailable")?;
        let permitted = || wumode_core::cleanup::cache_permitted(&d.dir, kind).unwrap_or(false);
        if !permitted() {
            return Err("protected");
        }
        cache::apply(kind, &image, live, |msg| {
            cleanup::confirm_action(&window, msg, "确认缓存操作") && permitted()
        })
        .map_err(cache_error)
    })
    .await
    .map_err(|_| "unavailable")?
}

#[tauri::command]
pub async fn cache_apply_batch(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    kinds: Vec<cache::Kind>,
) -> Result<Option<Vec<Result<cache::Receipt,&'static str>>>, &'static str> {
    let d=Arc::clone(state.inner());
    let generation=d.app_generation.load(std::sync::atomic::Ordering::Acquire);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard=d.candidates.try_lock().map_err(|_|"unavailable")?;
        let live=||generation==d.app_generation.load(std::sync::atomic::Ordering::Acquire)
            && visible(&window,&d) && d.job.lock().is_ok_and(|j|!j.delegated());
        if !(2..=4).contains(&kinds.len()) || !live(){return Err("unavailable");}
        let image=worker_image().map_err(|_|"unavailable")?;
        let mut prompt=String::from("运行以下本机缓存命令？清除后可能需要重新下载。");
        for (i,&kind) in kinds.iter().enumerate(){
            if kinds[..i].iter().any(|k| k.location()==kind.location()){return Err("changed");}
            let command=match kind {
                cache::Kind::Pip=>"pip cache purge · 清空下载和构建缓存",
                cache::Kind::Npm=>"npm cache verify · 回收无用缓存",
                cache::Kind::Pnpm=>"pnpm store prune · 清理未引用的包",
                cache::Kind::Uv=>"uv cache prune · 删除未使用条目",
            };
            prompt.push_str(&format!("\n{command} · {}",kind.location()));
        }
        if !cleanup::confirm_action(&window,&prompt,"清理所选工具缓存"){return Ok(None);}
        let mut results=vec![];
        for kind in kinds{
            let permitted=||wumode_core::cleanup::cache_permitted(&d.dir,kind).unwrap_or(false);
            results.push(if !live(){Err("unavailable")}else if !permitted(){Err("protected")}else{
                cache::apply(kind,&image,live,|_| live()&&permitted()).map_err(cache_error).and_then(|r|r.ok_or("changed"))
            });
        }
        Ok(Some(results))
    }).await.map_err(|_|"unavailable")?
}

#[tauri::command]
pub async fn cache_preview(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    kind: cache::Kind,
) -> Result<Option<cache::Preview>, &'static str> {
    let desktop = Arc::clone(state.inner());
    let generation = desktop
        .app_generation
        .load(std::sync::atomic::Ordering::Acquire);
    tauri::async_runtime::spawn_blocking(move || preview(&desktop, &window, generation, kind))
        .await
        .map_err(|_| "unavailable")?
}

fn preview(
    desktop: &Desktop,
    window: &tauri::WebviewWindow,
    generation: u64,
    kind: cache::Kind,
) -> Result<Option<cache::Preview>, &'static str> {
    let _guard = desktop.candidates.try_lock().map_err(|_| "unavailable")?;
    let live = || {
        generation
            == desktop
                .app_generation
                .load(std::sync::atomic::Ordering::Acquire)
            && visible(window, desktop)
    };
    let message = format!(
        "仅统计当前用户 AppData\\Local\\{} 的文件数与逻辑大小，并检查常用安装位置？不读取内容、不执行缓存命令、不清理文件。",
        kind.location()
    );
    if !live() || !cleanup::confirm_action(window, &message, "缓存只读预览") || !live() {
        return Ok(None);
    }
    let image = worker_image().map_err(|_| "unavailable")?;
    let result = cache::preview(kind, &image, live).map_err(cache_error)?;
    if !live() {
        return Err("unavailable");
    }
    Ok(Some(result))
}

#[tauri::command]
pub fn clear_installed(state: State<'_, Arc<Desktop>>, window: tauri::WebviewWindow) {
    if window.label() == "main" {
        state
            .app_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    }
}
