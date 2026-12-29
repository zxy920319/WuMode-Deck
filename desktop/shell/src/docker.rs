use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
use wumode_core::tools::docker::{Inventory, inventory};
#[derive(Default)]
pub(super) struct Session {
    next: AtomicU64,
    loaded: Mutex<Option<Arc<Inventory>>>,
    operation: Mutex<()>,
}
impl Session {
    pub(super) fn summary(&self, generation: u64, index: usize) -> Option<serde_json::Value> {
        let guard = self.loaded.lock().ok()?;
        if self.next.load(Ordering::Acquire) != generation {
            return None;
        }
        Some(serde_json::json!({"Docker 资源统计":guard.as_ref()?.totals.get(index)?}))
    }
    pub(super) fn metadata(&self, generation: u64, index: usize) -> Option<serde_json::Value> {
        let guard = self.loaded.lock().ok()?;
        if self.next.load(Ordering::Acquire) != generation {
            return None;
        }
        let mut item = serde_json::to_value(guard.as_ref()?.rows.get(index)?).ok()?;
        item.as_object_mut()?.remove("id");
        item.as_object_mut()?.remove("references");
        Some(serde_json::json!({"Docker":item}))
    }
    pub(super) fn clear(&self) {
        self.next.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut slot) = self.loaded.lock() {
            *slot = None
        }
    }
    fn valid(&self, d: &Desktop, w: &tauri::WebviewWindow, id: u64) -> bool {
        w.label() == "main"
            && w.is_visible().unwrap_or(false)
            && self.next.load(Ordering::Acquire) == id
            && d.job.lock().is_ok_and(|j| !j.paused && !j.quitting)
    }
}
#[tauri::command]
pub fn close_docker(state: State<'_, Arc<Desktop>>, window: tauri::WebviewWindow) {
    if window.label() == "main" {
        state.docker.clear()
    }
}
#[tauri::command]
pub async fn read_docker(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
) -> Result<Option<(u64, Arc<Inventory>)>, ()> {
    let d = state.inner().clone();
    if window.label() != "main" {
        return Err(());
    }
    tauri::async_runtime::spawn_blocking(move || read_snapshot(&d, &window, true))
        .await
        .map_err(|_| ())?
}
#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Remove { index: usize },
    PruneCache { days: Option<u16> },
    Protect { index: usize, locked: bool },
}
#[tauri::command]
pub async fn quick_docker(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    generation: u64,
    images: Vec<usize>,
    days: Option<u16>,
) -> Result<Vec<&'static str>, ()> {
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let s = &d.docker;
        let _lock = s.operation.try_lock().map_err(|_| ())?;
        let valid = || s.valid(&d, &window, generation) && cleanup::check(&window, &d);
        if !valid()
            || (images.is_empty() && days.is_none())
            || images.len() > 20
            || days.is_some_and(|n| !matches!(n, 1 | 3 | 7 | 30 | 90 | 180))
        {
            return Err(());
        }
        let view = s.loaded.lock().map_err(|_| ())?.clone().ok_or(())?;
        if images
            .iter()
            .enumerate()
            .any(|(i, &n)| !view.quick_image(n) || images[..i].contains(&n))
        {
            return Err(());
        }
        let mut prompt = format!("永久删除所选 {} 个本机 Docker 镜像，无法恢复。不会删除卷或容器。\n不会进入隔离区。",images.len());
        if let Some(n) = days {
            prompt.push_str(&format!("\n清除超过 {n} 天未使用的可回收构建缓存。"));
        }
        for &index in &images {
            let id = view.quick_image_id(index).ok_or(())?;
            if id.len()>80 {return Err(());}
            prompt.push('\n');
            prompt.push_str(id);
        }
        if !valid() || !cleanup::confirm_action(&window,&prompt,"确认清理 Docker 资源") {
            return Ok(vec!["cancelled";images.len()+usize::from(days.is_some())]);
        }
        {
            let mut slot = s.loaded.lock().map_err(|_| ())?;
            if !valid() || !slot.as_ref().is_some_and(|v| Arc::ptr_eq(v,&view)) {return Err(());}
            *slot=None;
        }
        // Consent is bound to this immutable inventory, these image IDs and the displayed age.
        let confirm = |_: &str| valid();
        let mut results = vec![];
        if let Some(n) = days {
            results.push(view.prune(&d.dir, n, valid, confirm).unwrap_or("unconfirmed"));
        }
        for index in images {
            results.push(if valid() {
                view.apply(&d.dir, Some(index), valid, confirm).unwrap_or("unconfirmed")
            } else {"expired"});
        }
        Ok(results)
    })
    .await
    .map_err(|_| ())?
}
#[derive(serde::Serialize)]
pub struct ActionResult {
    status: &'static str,
    before: Vec<[String; 4]>,
    report: Option<(u64, Arc<Inventory>)>,
}
#[tauri::command]
pub async fn docker_action(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    generation: u64,
    action: Action,
) -> Result<ActionResult, ()> {
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let s = &d.docker;
        let _lock = s.operation.try_lock().map_err(|_| ())?;
        let valid =
            || s.valid(&d, &window, generation) && d.job.lock().is_ok_and(|j| !j.delegated());
        if !valid() {
            return Err(());
        }
        let view = s.loaded.lock().map_err(|_| ())?.take().ok_or(())?;
        let maintain = |index, days| {
            view.maintain(&d.dir, index, days, valid, |message| {
                cleanup::confirm_action(&window, message, "确认本机 Docker 操作")
            }).map_err(|_| ())
        };
        let outcome = match action {
            Action::Remove { index } => maintain(Some(index), 30)?,
            Action::PruneCache { days } => maintain(None, days.unwrap_or(30))?,
            Action::Protect { index, locked } => {
                let status = view
                    .protect(&d.dir, index, locked, |message| {
                        valid()
                            && cleanup::confirm_action(&window, message, "Docker 保护")
                            && valid()
                    })
                    .map_err(|_| ())?;
                // Only preferences changed. Keep the original inventory timestamp and
                // rotate the generation through the same gate as a refreshed report.
                wumode_core::tools::docker::Maintenance {
                    status,
                    before: vec![],
                    after: Some(Arc::unwrap_or_clone(view.clone())),
                }
            }
        };
        if outcome.status=="cancelled" && outcome.after.is_none() {
            let mut slot=s.loaded.lock().map_err(|_|())?;
            if !valid(){return Err(());}
            *slot=Some(view.clone());
            return Ok(ActionResult{status:"cancelled",before:vec![],report:Some((generation,view))});
        }
        let report = if let Some(mut after) = outcome.after {
            after.load_protection(&d.dir).map_err(|_| ())?;
            if !valid() {
                return Err(());
            }
            let mut slot = s.loaded.lock().map_err(|_| ())?;
            let next = generation.wrapping_add(1);
            s.next
                .compare_exchange(generation, next, Ordering::AcqRel, Ordering::Acquire)
                .map_err(|_| ())?;
            let snapshot = Arc::new(after);
            *slot = Some(snapshot.clone());
            Some((next, snapshot))
        } else {
            None
        };
        Ok(ActionResult {
            status: outcome.status,
            before: outcome.before,
            report,
        })
    })
    .await
    .map_err(|_| ())?
}

pub(super) fn read_snapshot(
    d: &Arc<Desktop>,
    window: &tauri::WebviewWindow,
    prompt: bool,
) -> Result<Option<(u64, Arc<Inventory>)>, ()> {
    let s = &d.docker;
    let _lock = s.operation.try_lock().map_err(|_| ())?;
    let id = s.next.load(Ordering::Acquire);
    let valid = || s.valid(d, window, id);
    if !valid()
        || (prompt
            && !cleanup::confirm_action(
                window,
                "仅本次通过已核验的 Docker 工具读取本机容器、镜像、卷与容量？不连接远端，不读取个人配置，不清理资源。",
                "读取本机 Docker",
            ))
        || !valid()
    {
        return Ok(None);
    }
    let mut snapshot = inventory(valid).map_err(|_| ())?;
    snapshot.load_protection(&d.dir).map_err(|_| ())?;
    let view = Arc::new(snapshot);
    let rows = view.clone();
    let mut slot = s.loaded.lock().map_err(|_| ())?;
    // Rotate only on success. A cancelled refresh never consumes the current report.
    let next = id.wrapping_add(1);
    if !valid() || s.next.compare_exchange(id,next,Ordering::AcqRel,Ordering::Acquire).is_err(){
        return Ok(None);
    }
    *slot = Some(view);
    Ok(Some((next, rows)))
}
