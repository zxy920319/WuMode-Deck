//! One-shot local Waza preview. No window enumeration or session content.
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::*,
};

const TTL: u64 = 6000;
const LIMIT: usize = 32 * 1024 * 1024 + 65536 + 32768;
const PLAYING: u8 = 0;
const ENDED: u8 = 1;
const STOPPED: u8 = 2;
const FAILED: u8 = 3;

#[derive(Clone, Copy, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
enum Origin {
    Hub,
    Deck,
    Harness,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Event {
    id: String,
    origin: Origin,
    issued: u64,
    // Normalized point in the initiating WebView, independent of its zoom.
    anchor: Option<[f64; 2]>,
    target: Option<String>,
    muted: bool,
    custom: bool,
}

#[derive(Default)]
struct Recent(Vec<(String, Instant)>);
impl Recent {
    fn accept(&mut self, e: &Event, now: u64, clock: Instant) -> bool {
        self.0
            .retain(|(_, t)| clock.duration_since(*t) < Duration::from_secs(30));
        if !valid_id(&e.id)
            || !matches!(now.checked_sub(e.issued), Some(0..=TTL))
            || self.0.len() >= 128
            || self.0.iter().any(|(id, _)| id == &e.id)
        {
            return false;
        }
        self.0.push((e.id.clone(), clock));
        true
    }
}
fn valid_id(id: &str) -> bool {
    id.len() == 36 && id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Window {
    pub(super) raw: isize,
    pid: u32,
    thread: u32,
}
impl Window {
    #[cfg(test)]
    pub(super) fn test_identity(raw: isize) -> Self {
        Self {
            raw,
            pid: 1,
            thread: 2,
        }
    }

    fn visible(hwnd: HWND) -> Option<Self> {
        let mut pid = 0;
        // Win32 borrows the handle. Never send messages or attach to the target.
        unsafe {
            if hwnd.is_null() || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                return None;
            }
            let thread = GetWindowThreadProcessId(hwnd, &mut pid);
            (thread != 0 && pid != 0).then_some(Self {
                raw: hwnd as isize,
                pid,
                thread,
            })
        }
    }
    pub(super) fn foreground() -> Option<Self> {
        Self::visible(unsafe { GetForegroundWindow() })
    }
    pub(super) fn center(self) -> Option<[i32; 2]> {
        let mut r = RECT::default();
        if Self::visible(self.raw as HWND) != Some(self)
            || unsafe { GetWindowRect(self.raw as HWND, &mut r) } == 0
            || r.right <= r.left
            || r.bottom <= r.top
        {
            return None;
        }
        Some([r.left.midpoint(r.right), r.top.midpoint(r.bottom)])
    }
}
struct Binding {
    token: String,
    window: Window,
    created: Instant,
}
impl Binding {
    fn resolve(self, token: &str, foreground: Option<Window>) -> Option<Window> {
        (self.token == token
            && self.created.elapsed() < Duration::from_secs(5)
            && Some(self.window) == foreground)
            .then_some(self.window)
    }
}
#[derive(Clone, Copy, Serialize)]
pub struct Scene {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    source: [i32; 2],
    target: [i32; 2],
    muted: bool,
    scale: f64,
    volume: u8,
    reduced: bool,
}
fn scene(a: [i32; 2], b: [i32; 2], muted: bool) -> Option<Scene> {
    let axis = |x: i32, y: i32, pad: i32| -> Option<(i32, i32, i32, i32)> {
        let start = x.min(y).checked_sub(pad)?;
        let len = x.max(y).checked_add(pad)?.checked_sub(start)?;
        (len <= 16384).then_some((start, len, x - start, y - start))
    };
    let (left, width, x, u) = axis(a[0], b[0], 270)?;
    let (top, height, y, v) = axis(a[1], b[1], 440)?;
    (width * height <= 24_000_000).then_some(Scene {
        left,
        top,
        width,
        height,
        source: [x, y],
        target: [u, v],
        muted,
        scale: 1.,
        volume: 30,
        reduced: false,
    })
}
fn anchor(view: &WebviewWindow, at: Option<[f64; 2]>) -> Option<[i32; 2]> {
    let pos = view.inner_position().ok()?;
    let size = view.inner_size().ok()?;
    let [x, y] = at.unwrap_or([0.5, 0.5]);
    if ![x, y].into_iter().all(|n| (0.0..=1.0).contains(&n)) {
        return None;
    }
    Some([
        pos.x.checked_add((x * size.width as f64).round() as i32)?,
        pos.y.checked_add((y * size.height as f64).round() as i32)?,
    ])
}

struct Run {
    activation: Option<String>,
    label: String,
    scene: Scene,
    bytes: Option<Vec<u8>>,
    target: Option<Window>,
    status: Arc<AtomicU8>,
    issued: u64,
}
#[derive(Default)]
struct Host {
    recent: Recent,
    staged: Option<Vec<u8>>,
    binding: Option<Binding>,
    run: Option<Run>,
}
#[derive(Default)]
pub struct Player(Mutex<Host>);
fn host(app: &AppHandle) -> &Mutex<Host> {
    &app.state::<Player>().inner().0
}
fn main_window(view: &WebviewWindow) -> Result<(), ()> {
    if view.label() != "main"
        || !view.is_visible().unwrap_or(false)
        || view.is_minimized().unwrap_or(true)
    {
        return Err(());
    }
    Ok(())
}
pub fn stop_preview(app: &AppHandle) {
    stop_selected(app, false)
}
pub fn stop(app: &AppHandle) {
    stop_selected(app, true)
}
fn stop_selected(app: &AppHandle, include_live: bool) {
    let label = if let Ok(mut h) = host(app).lock() {
        h.staged = None;
        h.binding = None;
        h.run
            .as_ref()
            .filter(|r| include_live || r.activation.is_none())
            .map(|r| {
                r.status.store(STOPPED, Ordering::Release);
                r.label.clone()
            })
    } else {
        None
    };
    if let Some(window) = label.and_then(|id| app.get_webview_window(&id)) {
        let _ = window.destroy();
    }
}
#[tauri::command]
pub fn waza_stop(window: WebviewWindow) -> Result<(), ()> {
    if window.label() != "main" {
        return Err(());
    }
    stop(window.app_handle());
    Ok(())
}
// A test session is explicitly bound to ONE foreground window for ONE shot.
// A real adapter must supply its own verified session binding, never infer it.
#[tauri::command]
pub fn waza_bind(window: WebviewWindow, token: String) -> Result<(), ()> {
    main_window(&window)?;
    let target = Window::foreground().ok_or(())?;
    if !valid_id(&token) || target.pid == std::process::id() {
        return Err(());
    }
    host(window.app_handle()).lock().map_err(|_| ())?.binding = Some(Binding {
        token,
        window: target,
        created: Instant::now(),
    });
    Ok(())
}
#[tauri::command]
pub fn waza_stage(window: WebviewWindow, request: tauri::ipc::Request<'_>) -> Result<(), ()> {
    main_window(&window)?;
    let tauri::ipc::InvokeBody::Raw(data) = request.body() else {
        return Err(());
    };
    if data.is_empty() || data.len() > LIMIT {
        return Err(());
    }
    host(window.app_handle()).lock().map_err(|_| ())?.staged = Some(data.clone());
    Ok(())
}
#[tauri::command]
pub async fn waza_fire(window: WebviewWindow, event: Event) -> Result<bool, ()> {
    tauri::async_runtime::spawn_blocking(move || fire(window, event))
        .await
        .map_err(|_| ())?
}
fn fire(window: WebviewWindow, event: Event) -> Result<bool, ()> {
    main_window(&window)?;
    let app = window.app_handle();
    let a = anchor(&window, event.anchor).ok_or(())?;
    let fallback = anchor(&window, Some([0.72, 0.30])).ok_or(())?;
    let label = format!("waza-{:?}-{}", event.origin, event.id);
    let status = Arc::new(AtomicU8::new(PLAYING));
    let remote;
    {
        let mut h = host(app).lock().map_err(|_| ())?;
        if !h.recent.accept(&event, now(), Instant::now()) || h.run.is_some() {
            return Err(());
        }
        let binding = h.binding.take();
        remote = event
            .target
            .as_ref()
            .and_then(|token| binding?.resolve(token, Window::foreground()));
        let b = remote.and_then(Window::center).unwrap_or(fallback);
        let bytes = h.staged.take();
        if event.custom != bytes.is_some() {
            return Err(());
        }
        h.run = Some(Run {
            activation: None,
            label: label.clone(),
            scene: scene(a, b, event.muted).ok_or(())?,
            target: remote,
            bytes: Some(bytes.unwrap_or_default()),
            status: status.clone(),
            issued: event.issued,
        });
    }
    let result = present(app, &label, &status);
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.destroy();
    }
    host(app).lock().map_err(|_| ())?.run = None;
    result.map(|_| remote.is_some())
}
pub(super) fn submitted(
    app: &AppHandle,
    id: String,
    key: String,
    issued: u64,
    target: Window,
    bytes: Vec<u8>,
    muted: bool,
) -> bool {
    if !crate::waza_session::current(app, &key, target, muted)
        || bytes.is_empty()
        || bytes.len() > LIMIT
        || !matches!(now().checked_sub(issued), Some(0..2000))
    {
        return false;
    }
    let Some(center) = target.center() else {
        return false;
    };
    let Ok(mut h) = host(app).lock() else {
        return false;
    };
    let event = Event {
        id,
        issued,
        origin: Origin::Harness,
        anchor: None,
        target: None,
        muted,
        custom: true,
    };
    if h.run.is_some() || !h.recent.accept(&event, now(), Instant::now()) {
        return false;
    }
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(target.raw as HWND, &mut rect) } == 0 {
        return false;
    }
    let width = (rect.right - rect.left).clamp(240, 900);
    let Some(mut view) = scene(center, center, muted) else {
        return false;
    };
    view.left = center[0] - width / 2;
    view.width = width;
    view.source = [width / 2, 440];
    view.target = view.source;
    view.scale = f64::from(width.min((rect.bottom - rect.top).max(160) * 7 / 4)) / 320.;
    let p = crate::waza_library::prefs(app);
    view.scale *= f64::from(p.scale) / 100.;
    if p.scale > 100 {
        view.width = width * i32::from(p.scale) / 100;
        view.left = center[0] - view.width / 2;
        view.target[0] = view.width / 2;
        view.source = view.target;
    }
    let shift = i32::from(p.position) * (rect.bottom - rect.top) / 5;
    view.top += shift;
    view.target[1] -= shift;
    view.volume = p.volume;
    view.reduced = p.reduced;
    let label = format!("waza-live-{}", event.id);
    let status = Arc::new(AtomicU8::new(PLAYING));
    h.run = Some(Run {
        activation: Some(key),
        label: label.clone(),
        scene: view,
        bytes: Some(bytes),
        target: Some(target),
        status: status.clone(),
        issued,
    });
    drop(h);
    let ok = present(app, &label, &status).is_ok();
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.destroy();
    }
    if let Ok(mut h) = host(app).lock() {
        h.run = None
    }
    ok
}

fn valid_live(app: &AppHandle, run: &Run) -> bool {
    match &run.activation {
        None => true,
        Some(k) => run.target.is_some_and(|t| {
            crate::waza_session::current(app, k, t, run.scene.muted)
                && t.center()
                    == Some([
                        run.scene.left + run.scene.target[0],
                        run.scene.top + run.scene.target[1],
                    ])
        }),
    }
}

fn present(app: &AppHandle, label: &str, status: &AtomicU8) -> Result<(), ()> {
    let w = WebviewWindowBuilder::new(app, label, WebviewUrl::App("waza.html".into()))
        .title("Waza")
        .decorations(false)
        .visible(false)
        .focused(false)
        .focusable(false)
        .transparent(true)
        .shadow(false)
        .skip_taskbar(true)
        .resizable(false)
        .build()
        .map_err(|_| ())?;
    let started = Instant::now();
    loop {
        match status.load(Ordering::Acquire) {
            ENDED => return Ok(()),
            STOPPED | FAILED => return Err(()),
            _ => {}
        }
        if !host(app)
            .lock()
            .map_err(|_| ())?
            .run
            .as_ref()
            .is_some_and(|r| valid_live(app, r))
        {
            return Err(());
        }
        if started.elapsed() > Duration::from_secs(17) || w.hwnd().is_err() {
            return Err(());
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}
fn overlay<T>(w: &WebviewWindow, read: impl FnOnce(&mut Run) -> T) -> Result<T, ()> {
    let mut h = host(w.app_handle()).lock().map_err(|_| ())?;
    let r = h
        .run
        .as_mut()
        .filter(|r| r.label == w.label() && r.status.load(Ordering::Acquire) == PLAYING)
        .ok_or(())?;
    Ok(read(r))
}
#[tauri::command]
pub fn waza_data(window: WebviewWindow) -> Result<tauri::ipc::Response, ()> {
    overlay(&window, |r| {
        r.bytes.take().map(tauri::ipc::Response::new).ok_or(())
    })?
}
#[tauri::command]
pub fn waza_show(window: WebviewWindow) -> Result<Scene, ()> {
    let (s, target, issued) = overlay(&window, |r| {
        if !valid_live(window.app_handle(), r)
            || r.activation.is_some() && !matches!(now().checked_sub(r.issued), Some(0..2000))
        {
            return Err(());
        }
        Ok((r.scene, r.target, r.issued))
    })??;
    if !matches!(now().checked_sub(issued), Some(0..=TTL)) {
        return Err(());
    }
    if let Some(t) = target
        && (Window::foreground() != Some(t)
            || t.center() != Some([s.left + s.target[0], s.top + s.target[1]]))
    {
        return Err(());
    }
    window.set_ignore_cursor_events(true).map_err(|_| ())?;
    let hwnd = window.hwnd().map_err(|_| ())?.0;
    // The host is per-monitor DPI aware. Reapply physical bounds after WM_DPICHANGED.
    unsafe {
        for flags in [SWP_NOACTIVATE, SWP_NOACTIVATE | SWP_SHOWWINDOW] {
            if SetWindowPos(hwnd, HWND_TOPMOST, s.left, s.top, s.width, s.height, flags) == 0 {
                return Err(());
            }
        }
    }
    let mut s = s;
    if s.source != s.target && window.label().starts_with("waza-live-") {
        s.target = s.source;
    }
    let prefs = crate::waza_library::prefs(window.app_handle());
    s.volume = prefs.volume;
    s.reduced = prefs.reduced;
    Ok(s)
}
#[tauri::command]
pub fn waza_frame(window: WebviewWindow, audio: bool, offset: Option<f64>) -> Result<(), ()> {
    overlay(&window, |r| {
        if r.activation.is_some() {
            let hwnd = window.hwnd().map_err(|_| ())?.0;
            let transparent =
                unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0 };
            let focus = valid_live(window.app_handle(), r);
            crate::waza_session::note(&format!(
                "frame_ms={} focus={} clickthrough={} muted={} audio_scheduled={} schedule_gap_ms={:?}",
                now().saturating_sub(r.issued),
                focus,
                transparent,
                r.scene.muted,
                audio,
                offset
            ));
            if !transparent || !focus {
                r.status.store(STOPPED, Ordering::Release);
                return Err(());
            }
        }
        Ok(())
    })?
}
#[tauri::command]
pub fn waza_end(window: WebviewWindow, ok: bool) -> Result<(), ()> {
    overlay(&window, |r| {
        r.status
            .store(if ok { ENDED } else { FAILED }, Ordering::Release)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_fresh_unique_events_from_supported_sources() {
        let clock = Instant::now();
        let mut seen = Recent::default();
        for (i, name) in ["hub", "deck", "harness"].iter().enumerate() {
            let mut e:Event=serde_json::from_value(serde_json::json!({"origin":name,"id":format!("{i:036}"),"issued":10000,"muted":true,"custom":false})).unwrap();
            assert!(!seen.accept(&e, 16001, clock));
            assert!(!seen.accept(&e, 9999, clock));
            assert!(seen.accept(&e, 10001, clock));
            e.origin = Origin::Deck;
            assert!(!seen.accept(&e, 10002, clock));
        }
    }
    #[test]
    fn negative_desktop_preserves_physical_endpoints() {
        let s = scene([2300, 800], [-4460, 100], true).unwrap();
        assert_eq!(s.source, [7030, 1140]);
        assert_eq!(s.target, [270, 440]);
        assert_eq!(s.left, -4730);
        assert!(scene([i32::MIN, 0], [100, 0], false).is_none());
        assert!(scene([0, 0], [14000, 14000], false).is_none());
    }
    #[test]
    fn reject_other_session_or_reused_window_or_minimized_target() {
        let window = Window {
            raw: 1,
            pid: 1,
            thread: 2,
        };
        let binding = || Binding {
            token: "expected".into(),
            window,
            created: Instant::now(),
        };
        assert_eq!(binding().resolve("expected", Some(window)), Some(window));
        assert!(binding().resolve("wrong", Some(window)).is_none());
        assert!(binding().resolve("expected", None).is_none());
        assert!(
            binding()
                .resolve("expected", Some(Window { pid: 2, ..window }))
                .is_none()
        );
    }
}

// Standalone native smoke. Never open the product profile, initialize jobs or
// send input. Only compare the foreground handle and hit-test result in memory.
#[cfg(feature = "smoke")]
pub fn smoke(mut context: tauri::Context<tauri::Wry>) {
    context.config_mut().app.windows.clear();
    context.config_mut().identifier.push_str(".waza-test");
    let app = tauri::Builder::default()
        .manage(Player::default())
        .invoke_handler(tauri::generate_handler![waza_data, waza_show, waza_end])
        .setup(|app| {
            let app = app.handle().clone();
            std::thread::spawn(move || {
                let result = probe(&app);
                app.exit(match result {
                    Ok(()) => 0,
                    Err(code) => code,
                });
            });
            Ok(())
        })
        .build(context)
        .expect("build Waza smoke");
    app.run(|_, event| {
        if let tauri::RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit()
        }
    });
}
#[cfg(feature = "smoke")]
fn probe(app: &AppHandle) -> Result<(), i32> {
    use windows_sys::Win32::Foundation::POINT;
    let displays = app.available_monitors().map_err(|_| 10)?;
    let primary = app.primary_monitor().map_err(|_| 10)?.ok_or(10)?;
    let other = displays
        .iter()
        .filter(|d| d.position().x < 0)
        .max_by_key(|d| ((d.scale_factor() - primary.scale_factor()).abs() * 100.0) as i32)
        .ok_or(11)?;
    let point = |d: &tauri::Monitor| {
        [
            d.position().x + (d.size().width / 2) as i32,
            d.position().y + (d.size().height / 2) as i32,
        ]
    };
    let a = point(&primary);
    let b = point(other);
    let s = scene(a, b, true).ok_or(12)?;
    let label = "waza-native-test";
    let status = Arc::new(AtomicU8::new(PLAYING));
    host(app).lock().map_err(|_| 13)?.run = Some(Run {
        activation: None,
        label: label.into(),
        scene: s,
        bytes: Some(Vec::new()),
        target: None,
        status: status.clone(),
        issued: now(),
    });
    let focus = unsafe { GetForegroundWindow() } as isize;
    let result = std::thread::scope(|scope| {
        let watch = scope.spawn(|| {
            let deadline = Instant::now() + Duration::from_secs(8);
            while Instant::now() < deadline {
                if let Some(w) = app.get_webview_window(label)
                    && w.is_visible().unwrap_or(false)
                {
                    let hwnd = w.hwnd().map_err(|_| 14)?.0;
                    let mut r = RECT::default();
                    unsafe {
                        if GetForegroundWindow() as isize != focus {
                            return Err(15);
                        }
                        if GetWindowRect(hwnd, &mut r) == 0
                            || [r.left, r.top, r.right - r.left, r.bottom - r.top]
                                != [s.left, s.top, s.width, s.height]
                        {
                            return Err(16);
                        }
                        if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT == 0 {
                            return Err(17);
                        }
                        for [x, y] in [a, b] {
                            if GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) == hwnd {
                                return Err(18);
                            }
                        }
                    }
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(19)
        });
        let result = present(app, label, &status);
        watch.join().map_err(|_| 20)??;
        result.map_err(|_| 21)
    });
    if let Some(w) = app.get_webview_window(label) {
        w.destroy().map_err(|_| 22)?;
    }
    result?;
    // A corrupt archive never shows a surface. An interrupted performance
    // must release the window without leaving the renderer or timers alive.
    for (name, data, expected) in [
        ("waza-corrupt", vec![0x50, 0x4b, 0], FAILED),
        ("waza-cancel", Vec::new(), STOPPED),
    ] {
        let flag = Arc::new(AtomicU8::new(PLAYING));
        host(app).lock().map_err(|_| 13)?.run = Some(Run {
            activation: None,
            label: name.into(),
            scene: s,
            bytes: Some(data),
            target: None,
            status: flag.clone(),
            issued: now(),
        });
        std::thread::scope(|scope| {
            if expected == STOPPED {
                scope.spawn(|| {
                    let start = Instant::now();
                    while start.elapsed() < Duration::from_secs(7) {
                        if app
                            .get_webview_window(name)
                            .is_some_and(|w| w.is_visible().unwrap_or(false))
                        {
                            stop(app);
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(40));
                    }
                });
            }
            let _ = present(app, name, &flag);
        });
        if let Some(w) = app.get_webview_window(name) {
            let _ = w.destroy();
        }
        if flag.load(Ordering::Acquire) != expected {
            return Err(24);
        }
    }
    if primary.scale_factor() == other.scale_factor() {
        return Err(23);
    }
    Ok(())
}
