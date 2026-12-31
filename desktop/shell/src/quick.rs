//! Explicit local picker. Never synthesize keystrokes or infer chat identity.
use crate::{Desktop, waza::Window};
use std::{
    ptr::null_mut,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HWND},
    System::{DataExchange::*, Memory::*, Threading::GetCurrentThreadId},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use wumode_core::tools::onboarding::{
    Result,
    waza_catalog::{Catalog, Match},
};

const LABEL: &str = "waza-quick";
struct Registration {
    thread: u32,
    key: String,
    worker: thread::JoinHandle<()>,
}
impl Registration {
    fn new(key: String, on_press: impl Fn() + Send + 'static) -> Result<Self> {
        let (prefix, letter) = key.rsplit_once('+').ok_or("invalid")?;
        let modifier = match prefix {
            "Alt" => MOD_ALT,
            "Ctrl+Alt" => MOD_CONTROL | MOD_ALT,
            "Ctrl+Shift" => MOD_CONTROL | MOD_SHIFT,
            _ => return Err("invalid"),
        };
        if letter.len() != 1 || !letter.as_bytes()[0].is_ascii_uppercase() {
            return Err("invalid");
        }
        let vk = u32::from(letter.as_bytes()[0]);
        let (tx, rx) = mpsc::channel();
        let worker = thread::spawn(move || unsafe {
            let mut msg = MSG::default();
            PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
            if RegisterHotKey(null_mut(), 1, modifier | MOD_NOREPEAT, vk) == 0 {
                return;
            }
            if tx.send(GetCurrentThreadId()).is_ok() {
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    if msg.message == WM_HOTKEY && msg.wParam == 1 {
                        on_press()
                    }
                }
            }
            UnregisterHotKey(null_mut(), 1);
        });
        let thread = rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "conflict")?;
        Ok(Self {
            thread,
            key,
            worker,
        })
    }
    fn stop(self) {
        unsafe {
            if PostThreadMessageW(self.thread, WM_QUIT, 0, 0) != 0 {
                let _ = self.worker.join();
            }
        }
    }
}

#[derive(Default)]
pub struct Panel {
    hotkey: Mutex<Option<Registration>>,
    state: Mutex<State>,
    loading: Mutex<()>,
}
#[derive(Default)]
struct State {
    epoch: u64,
    generation: u64,
    active: Option<(Instant, Option<Window>)>,
    data: Catalog,
    refreshed: Option<Instant>,
}
impl State {
    fn clear(&mut self) {
        *self = Self {
            epoch: self.epoch + 1,
            generation: self.generation + 1,
            ..Self::default()
        }
    }
    fn check(&self, id: u64) -> Result<()> {
        if self.epoch == id && self.active.is_some() {
            Ok(())
        } else {
            Err("closed")
        }
    }
}

pub fn invalidate(window: &WebviewWindow) {
    crate::waza_pair::shutdown(window.app_handle());
    crate::waza_session::evict(window.app_handle());
    if let Some(panel) = window.try_state::<Panel>() {
        panel.state.lock().unwrap().clear();
        if let Some(w) = window.get_webview_window(LABEL) {
            let _ = w.hide();
            let _ = w.eval("window.dispatchEvent(new Event('clear'))");
        }
    }
}
pub fn shutdown(app: &AppHandle) {
    crate::waza_pair::shutdown(app);
    if let Some(panel) = app.try_state::<Panel>() {
        if let Some(old) = panel.hotkey.lock().unwrap().take() {
            old.stop()
        }
        panel.state.lock().unwrap().clear();
    }
}

fn prepare(app: &AppHandle) -> Result<WebviewWindow> {
    if let Some(w) = app.get_webview_window(LABEL) {
        return Ok(w);
    }
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("quick.html".into()))
        .title("Waza")
        .decorations(false)
        .skip_taskbar(true)
        .resizable(false)
        .inner_size(570., 420.)
        .visible(false)
        .focused(false)
        .always_on_top(true)
        .build()
        .map_err(|_| "window")
}

#[tauri::command]
pub async fn quick_key(window: WebviewWindow, key: Option<String>) -> Result<()> {
    if window.label() != "main" || !crate::product_enabled() {
        return Err("restricted");
    }
    let app = window.app_handle().clone();
    let p = app.state::<Panel>();
    let mut guard = p.hotkey.lock().unwrap();
    if guard.as_ref().map(|r| &r.key) == key.as_ref() {
        return Ok(());
    }
    let next = if let Some(key) = key {
        prepare(&app)?;
        let a = app.clone();
        Some(Registration::new(key, move || open(&a))?)
    } else {
        None
    };
    if let Some(old) = std::mem::replace(&mut *guard, next) {
        old.stop()
    }
    if guard.is_none() {
        invalidate(&window)
    }
    Ok(())
}

pub fn open(app: &AppHandle) {
    if !crate::product_enabled() {
        return;
    }
    let origin = Window::foreground();
    let start = Instant::now();
    let app = app.clone();
    thread::spawn(move || {
        let Ok(w) = prepare(&app) else {
            crate::show(&app);
            return;
        };
        let panel = app.state::<Panel>();
        let is_panel = origin.is_some_and(|o| w.hwnd().is_ok_and(|h| h.0 == o.raw as HWND));
        {
            let mut s = panel.state.lock().unwrap();
            if s.active.is_none() || !is_panel {
                s.active = Some((start, origin));
                s.epoch += 1;
            }
        }
        if let Some([x, y]) = origin.and_then(Window::center)
            && let Ok(Some(m)) = w.monitor_from_point(f64::from(x), f64::from(y))
        {
            let area = m.work_area();
            let scale = m.scale_factor();
            let width = (570. * scale).min(f64::from(area.size.width)) as u32;
            let height = (420. * scale).min(f64::from(area.size.height)) as u32;
            let _ = w.set_position(PhysicalPosition::new(
                area.position.x + ((area.size.width - width) / 2) as i32,
                area.position.y + ((area.size.height - height) / 3) as i32,
            ));
            let _ = w.set_size(tauri::PhysicalSize::new(width, height));
        } else {
            let _ = w.center();
        }
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.eval("window.dispatchEvent(new Event('activate'))");
    });
}

fn visible(w: &WebviewWindow) -> Result<()> {
    if crate::product_enabled() && w.label() == LABEL && w.is_visible().unwrap_or(false) {
        Ok(())
    } else {
        Err("closed")
    }
}
#[tauri::command]
pub fn quick_active(window: WebviewWindow) -> Option<u64> {
    visible(&window).ok()?;
    let panel = window.state::<Panel>();
    let s = panel.state.lock().ok()?;
    s.active.map(|_| s.epoch)
}

#[tauri::command]
pub async fn quick_load(window: WebviewWindow, epoch: u64) -> Result<String> {
    visible(&window)?;
    tauri::async_runtime::spawn_blocking(move || sync(window.app_handle(), Some(epoch)))
        .await
        .map_err(|_| "unavailable")?
}

pub(super) fn sync(app: &AppHandle, epoch: Option<u64>) -> Result<String> {
    let p = app.state::<Panel>();
    let _serial = p.loading.lock().unwrap();
    let d = app.state::<Arc<Desktop>>();
    let s = p.state.lock().unwrap();
    if let Some(e) = epoch {
        s.check(e)?;
    }
    if s.refreshed
        .is_some_and(|t| t.elapsed() < Duration::from_secs(12))
        && s.data.snapshot.current(&d.dir)
    {
        return Ok(s.data.snapshot.workspace().to_owned());
    }
    let previous = s.data.snapshot.clone();
    let generation = s.generation;
    drop(s);
    let result = previous.authorized(&d.dir);
    let mut s = p.state.lock().unwrap();
    if s.generation != generation {
        return Err("closed");
    }
    // A transport failure does not invalidate a still-current local grant.
    // Keep the last checked catalog within its freshness window and recheck soon.
    if matches!(result,Err("unavailable")) && previous.current(&d.dir)
        && s.refreshed.is_some_and(|at|at.elapsed()<Duration::from_secs(60)) {
        return Err("unavailable");
    }
    let fresh = result.inspect_err(|_| {
        s.data = Catalog::default();
        s.refreshed = None;
        crate::waza_session::evict(app);
    })?;
    if !crate::waza_session::replace(app, &mut s.data, fresh) {
        return Err("changed");
    }
    let at = Instant::now();
    s.refreshed = Some(at);
    let expiry_app = app.clone();
    thread::spawn(move || {
        let app=expiry_app;
        thread::sleep(Duration::from_secs(300));
        let p = app.state::<Panel>();
        let mut s = p.state.lock().unwrap();
        if s.refreshed == Some(at) {
            crate::waza_session::evict(&app);
            s.data = Catalog::default();
            s.refreshed = None;
        }
    });
    if let Some(e) = epoch {
        s.check(e)?;
    }
    let workspace=s.data.snapshot.workspace().to_owned();
    drop(s);
    crate::waza_pair::resume(app);
    Ok(workspace)
}
pub(super) fn catalog<T>(app: &AppHandle, op: impl FnOnce(&mut Catalog) -> Result<T>) -> Result<T> {
    let d = app.state::<Arc<Desktop>>();
    let panel = app.state::<Panel>();
    let mut s = panel.state.lock().map_err(|_| "closed")?;
    if s.refreshed
        .is_none_or(|t| t.elapsed() > Duration::from_secs(60))
        || !s.data.snapshot.current(&d.dir)
    {
        s.data = Catalog::default();
        s.refreshed = None;
        crate::waza_session::evict(app);
        return Err("changed");
    }
    op(&mut s.data)
}
pub(super) fn main_copy(window: &WebviewWindow, space: &str, id: &str, version: u64) -> Result<()> {
    let h = window.hwnd().map_err(|_| "window")?.0;
    if unsafe { GetForegroundWindow() } != h {
        return Err("focus");
    }
    catalog(window.app_handle(), |c| {
        if c.snapshot.workspace() != space {
            return Err("changed");
        }
        c.copy(id, version, |text| clipboard(h, text))
    })
}

#[tauri::command]
pub fn quick_search(window: WebviewWindow, epoch: u64, query: String) -> Result<Vec<Match>> {
    visible(&window)?;
    let p = window.state::<Panel>();
    let s = p.state.lock().unwrap();
    s.check(epoch)?;
    if query.len() > 4096 || s.refreshed.is_none() {
        return Err("changed");
    }
    Ok(s.data.snapshot.search(&query))
}

fn clipboard(hwnd: HWND, body: &str) -> bool {
    let words: Vec<u16> = body.encode_utf16().chain([0]).collect();
    // Allocate before opening. Only a successful SetClipboardData transfers ownership.
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, words.len() * 2);
        if mem.is_null() {
            return false;
        }
        let dst = GlobalLock(mem);
        if dst.is_null() {
            GlobalFree(mem);
            return false;
        }
        std::ptr::copy_nonoverlapping(words.as_ptr(), dst.cast(), words.len());
        GlobalUnlock(mem);
        let mut copied = false;
        if OpenClipboard(hwnd) != 0 {
            copied = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null();
            CloseClipboard();
        }
        if !copied {
            GlobalFree(mem);
        }
        copied
    }
}

#[tauri::command]
pub fn quick_finish(
    window: WebviewWindow,
    epoch: u64,
    choice: Option<(String, u64)>,
    restore: bool,
) -> Result<bool> {
    visible(&window)?;
    let p = window.state::<Panel>();
    let hwnd = window.hwnd().map_err(|_| "window")?.0;
    let origin = {
        let mut s = p.state.lock().unwrap();
        s.check(epoch)?;
        if let Some((id, v)) = choice {
            if unsafe { GetForegroundWindow() } != hwnd {
                return Err("focus");
            }
            let d = window.state::<Arc<Desktop>>();
            if s.refreshed
                .is_none_or(|t| t.elapsed() > Duration::from_secs(60))
                || !s.data.snapshot.current(&d.dir)
            {
                s.data = Catalog::default();
                s.refreshed = None;
                return Err("changed");
            }
            s.data
                .copy_to(&id, v, None, |body| clipboard(hwnd, body))?;
            crate::waza_session::note("copied");
        }
        s.active.take().and_then(|(_, w)| w)
    };
    let mut ok = !restore;
    if restore
        && unsafe { GetForegroundWindow() } == hwnd
        && let Some(o) = origin
        && o.center().is_some()
    {
        unsafe {
            SetForegroundWindow(o.raw as HWND);
        }
        ok = Window::foreground() == Some(o);
    }
    if ok {
        let _ = window.hide();
    } else {
        // Keep the result visible briefly without attempting another activation.
        let w = window.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(1800));
            let p = w.state::<Panel>();
            if p.state.lock().unwrap().epoch == epoch {
                let _ = w.hide();
            }
        });
    }
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_key() {
        for k in ["W", "Alt+", "Alt+WW", "Alt+1", "Alt+F4", "Win+W"] {
            assert!(matches!(Registration::new(k.into(), || {}), Err("invalid")))
        }
    }
    #[test]
    #[ignore = "requires an interactive desktop and a free key"]
    fn registration_lifecycle() {
        let key = "Ctrl+Alt+J".to_string();
        let first = Registration::new(key.clone(), || {}).unwrap();
        assert!(matches!(
            Registration::new(key.clone(), || {}),
            Err("conflict")
        ));
        first.stop();
        Registration::new(key, || {}).unwrap().stop()
    }
}

pub(super) fn authorized_effect(app: &AppHandle, id: &str) -> Option<wumode_core::waza::Effect> {
    let d = app.state::<Arc<Desktop>>();
    let panel = app.state::<Panel>();
    let s = panel.state.lock().ok()?;
    if s.refreshed?.elapsed() > Duration::from_secs(60) || !s.data.snapshot.current(&d.dir) {
        return None;
    }
    s.data.library.items().find(|r| r.id == id)?.effect.clone()
}

pub(super) fn resolve(
    app: &AppHandle,
    session: &str,
    text: &str,
    edits: bool,
) -> Option<wumode_core::waza::Hit> {
    let d = app.state::<Arc<Desktop>>();
    let panel = app.state::<Panel>();
    let mut s = panel.state.try_lock().ok()?;
    if s.active.is_some()
        || s.refreshed?.elapsed() > Duration::from_secs(60)
        || !s.data.snapshot.current(&d.dir)
    {
        return None;
    }
    let ws = s.data.snapshot.workspace().to_owned();
    match s
        .data
        .library
        .resolve(&ws, session, text, edits, Instant::now())
    {
        wumode_core::waza::Resolution::Matched(hit) => Some(hit),
        _ => None,
    }
}

#[cfg(feature = "smoke")]
pub(super) fn warm(app: &AppHandle) -> Result<()> {
    let a = app.clone();
    prepare(app)?;
    let panel = app.state::<Panel>();
    *panel.hotkey.lock().unwrap() = Some(Registration::new("Alt+W".into(), move || open(&a))?);
    let d = app.state::<Arc<Desktop>>();
    let _loading = panel.loading.lock().unwrap();
    let snapshot = panel.state.lock().unwrap().data.snapshot.clone();
    let fresh = snapshot.authorized(&d.dir)?;
    let mut s = panel.state.lock().unwrap();
    if !crate::waza_session::replace(app, &mut s.data, fresh) {
        return Err("invalid");
    }
    s.refreshed = Some(Instant::now());
    Ok(())
}
