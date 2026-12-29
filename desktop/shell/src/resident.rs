use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
use wumode_core::resident::{Loaded, loaded};
#[derive(Default)]
pub(super) struct Session {
    next: AtomicU64,
    loaded: Mutex<Option<Loaded>>,
    operation: Mutex<()>,
}
impl Session {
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
// Do not publish a late snapshot after hiding, pausing, or leaving the view.
fn current_read<T>(
    valid: impl Fn() -> bool,
    read: impl FnOnce() -> Result<T, ()>,
) -> Result<Option<T>, ()> {
    if !valid() {
        return Ok(None);
    }
    let result = read();
    if !valid() {
        return Ok(None);
    }
    result.map(Some)
}

#[test]
fn resident_snapshot_skips_inactive_and_drops_late_replies() {
    use std::cell::Cell;
    let active = Cell::new(false);
    let valid = || active.get();
    assert_eq!(
        current_read::<usize>(valid, || panic!("inactive read")),
        Ok(None)
    );
    active.set(true);
    assert_eq!(
        current_read(valid, || Ok(Vec::<String>::new())),
        Ok(Some(vec![]))
    );
    assert_eq!(current_read::<usize>(valid, || Err(())), Err(()));
    assert_eq!(
        current_read(valid, || {
            active.set(false);
            Ok(42)
        }),
        Ok(None)
    );
}

#[tauri::command]
pub fn close_models(state: State<'_, Arc<Desktop>>, window: tauri::WebviewWindow) {
    if window.label() == "main" {
        state.resident.clear()
    }
}
#[tauri::command]
pub async fn read_models(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
) -> Result<Option<(u64, Vec<wumode_core::resident::Resident>)>, ()> {
    let d = state.inner().clone();
    if window.label() != "main" {
        return Err(());
    }
    d.resident.clear();
    let id = d.resident.next.load(Ordering::Acquire);
    tauri::async_runtime::spawn_blocking(move || {
        let s = &d.resident;
        let _lock = s.operation.try_lock().map_err(|_| ())?;
        let valid = || s.valid(&d, &window, id);
        if !valid()
            || !cleanup::confirm_action(
                &window,
                "仅本次向本机 Ollama 查询驻留模型、摘要和内存？不发送提示词，不下载或卸载。",
                "查询本机模型",
            )
            || !valid()
        {
            return Ok(None);
        }
        let Some(view) = current_read(valid, || loaded().map_err(|_| ()))? else {
            return Ok(None);
        };
        let rows = view.models.clone();
        let mut slot = s.loaded.lock().map_err(|_| ())?;
        if s.next.load(Ordering::Acquire) != id {
            return Ok(None);
        }
        *slot = Some(view);
        Ok(Some((id, rows)))
    })
    .await
    .map_err(|_| ())?
}
#[tauri::command]
pub async fn unload_model(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    generation: u64,
    index: usize,
) -> Result<(&'static str, Option<(u64, Vec<wumode_core::resident::Resident>)>), ()> {
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let s = &d.resident;
        let _lock = s.operation.try_lock().map_err(|_| ())?;
        let valid = || s.valid(&d, &window, generation) && d.job.lock().is_ok_and(|j| !j.delegated());
        if !valid() {
            return Err(());
        }
        let mut view = s.loaded.lock().map_err(|_| ())?.take().ok_or(())?;
        let status = view.unload(&d.dir,index,valid,|row|cleanup::confirm_action(&window,&format!("请求本机 Ollama 从内存卸载 {}？无法检查其他程序的推理状态。仅当你确认没有其他程序使用此模型时继续，否则请取消。保留文件和服务。\n摘要 {}",row.name,row.digest),"确认卸载驻留模型")).map_err(|_| ())?;
        if !valid() || !matches!(status, "released" | "cancelled" | "busy") {
            return Ok((status, None));
        }
        if status == "released" {
            view.models.remove(index);
        }
        // Keep the original deadline, but reject old indices after any action.
        let rows = view.models.clone();
        let mut slot = s.loaded.lock().map_err(|_| ())?;
        let next = generation.wrapping_add(1);
        s.next.compare_exchange(generation, next, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| ())?;
        *slot = Some(view);
        Ok((status, Some((next, rows))))
    })
    .await
    .map_err(|_| ())?
}
