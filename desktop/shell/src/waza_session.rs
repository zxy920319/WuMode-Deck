//! Thread-scoped submission receiver. Raw matcher input belongs only to the
//! reader thread and is never placed on the Tauri event bus or in preferences.
use crate::{
    quick,
    waza::{self, Window},
    waza_library,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::Child,
    sync::{Arc, Mutex},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, WebviewWindow};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use wumode_core::tools::onboarding::waza_catalog;
use wumode_core::{tools::onboarding::waza_catalog::Catalog, waza::Effect};

const FRESH: u64 = 2000;
const LEASE: u64 = 240;
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
        && s.bytes().any(|b| b != b'0' && b != b'-')
}
#[derive(Deserialize)]
struct Event {
    version: u32,
    kind: String,
    source: String,
    session_ref: String,
    submission_id: String,
    target_ref: String,
    submitted_at: String,
    matching: String,
}
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Frame {
    Panel {
        url: String,
    },
    Lease {
        hwnd: isize,
        target_ref: String,
        at_ms: u64,
    },
    Submit {
        hwnd: isize,
        event: Event,
        text: String,
    },
}
#[derive(Default)]
struct Gate {
    session: String,
    lease: Option<(String, Window, u64)>,
    last: u64,
    seen: std::collections::HashSet<String>,
}
impl Gate {
    fn target(&self, window: Window, at: u64) -> Option<&str> {
        let (key, w, t) = self.lease.as_ref()?;
        (*w == window && at.checked_sub(*t)? < LEASE).then_some(key)
    }
    fn accept(&mut self, e: &Event, window: Window, at: u64) -> Option<u64> {
        if e.version != 1
            || e.kind != "PromptSubmitted"
            || e.source != "codex-desktop"
            || e.matching != "local_text"
            || e.session_ref != self.session
            || !uuid(&e.submission_id)
            || self.target(window, at)? != e.target_ref
        {
            return None;
        }
        let stamp = OffsetDateTime::parse(&e.submitted_at, &Rfc3339)
            .ok()?
            .unix_timestamp_nanos();
        let stamp = u64::try_from(stamp / 1_000_000).ok()?;
        if stamp <= self.last
            || at.checked_sub(stamp)? >= FRESH
            || self.seen.len() >= 1024
            || !self.seen.insert(e.submission_id.clone())
        {
            return None;
        }
        self.last = stamp;
        Some(stamp)
    }
}
pub(super) struct Asset {
    pub item: String,
    pub effect: Effect,
    pub bytes: Arc<Vec<u8>>,
}
#[derive(Default)]
struct State {
    gate: Gate,
    child: Option<Child>,
    assets: Vec<Asset>,
    space: String,
    url: Option<String>,
    paused: bool,
    muted: bool,
    generation: u64,
}
#[derive(Default)]
pub(super) struct Session(Mutex<State>);

pub(super) fn note(msg: &str) {
    #[cfg(feature = "smoke")]
    if std::env::args_os().skip(1).eq(["--waza-session-test"]) {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("waza-test.log")
        {
            let _ = writeln!(f, "{} {msg}", now());
        }
    }
    #[cfg(not(feature = "smoke"))]
    let _ = msg;
}
pub(super) fn capture(app: &AppHandle, origin: Option<Window>) -> Option<String> {
    let state = app.try_state::<Session>()?;
    let s = state.0.lock().ok()?;
    s.gate.target(origin?, now())?;
    Some(s.gate.session.clone())
}
pub(super) fn current(app: &AppHandle, target: &str, w: Window, muted: bool) -> bool {
    if Window::foreground() != Some(w) {
        return false;
    }
    let Some(state) = app.try_state::<Session>() else {
        return false;
    };
    let Ok(s) = state.0.lock() else { return false };
    !s.paused && (muted || !s.muted) && s.gate.target(w, now()) == Some(target)
}

// An explicitly supplied local pack may be mapped only by the isolated smoke.
// Normal snapshots always keep the exact version and digest issued by Hub.
pub(super) fn replace(
    app: &AppHandle,
    catalog: &mut Catalog,
    snapshot: waza_catalog::Snapshot,
) -> bool {
    #[cfg(feature = "smoke")]
    let mut previous = if std::env::args_os().skip(1).eq(["--waza-session-test"]) {
        Some(std::mem::take(&mut catalog.library))
    } else {
        None
    };
    if !catalog.replace(snapshot) {
        return false;
    }
    #[cfg(feature = "smoke")]
    if std::env::args_os().skip(1).eq(["--waza-session-test"]) {
        let state = app.state::<Session>();
        let s = state.0.lock().unwrap();
        let Some(asset) = s.assets.first() else {
            return false;
        };
        let mut rows: Vec<_> = catalog.library.items().cloned().collect();
        let Some(item) = rows.iter_mut().find(|r| r.id == asset.item) else {
            return false;
        };
        if item.effect.is_some() {
            return false;
        }
        item.effect = Some(asset.effect.clone());
        let Some(mut library) = previous.take() else {
            return false;
        };
        if !library.replace(catalog.snapshot.workspace(), rows) {
            return false;
        }
        catalog.library = library;
        return true;
    }
    let session = app.state::<Session>();
    let mut s = session.0.lock().unwrap();
    if s.space != catalog.snapshot.workspace() {
        s.assets.clear();
        s.space = catalog.snapshot.workspace().into();
    }
    s.assets
        .retain(|a| catalog.snapshot.effect(&a.item) == Some(&a.effect));
    true
}
pub(super) fn inventory(app: &AppHandle) -> (Vec<String>, usize) {
    let state = app.state::<Session>();
    let s = state.0.lock().unwrap();
    (
        s.assets.iter().map(|a| a.item.clone()).collect(),
        s.assets.iter().map(|a| a.bytes.len()).sum(),
    )
}
pub(super) fn bytes(app: &AppHandle, id: &str, effect: &Effect) -> Option<Vec<u8>> {
    let state = app.state::<Session>();
    let s = state.0.lock().ok()?;
    Some(
        s.assets
            .iter()
            .find(|a| a.item == id && a.effect == *effect)?
            .bytes
            .as_ref()
            .clone(),
    )
}
pub(super) fn evict(app: &AppHandle) {
    if let Some(state) = app.try_state::<Session>() {
        let mut s = state.0.lock().unwrap();
        s.assets.clear();
        s.space.clear();
    }
}
pub(super) fn shutdown(app: &AppHandle) {
    if let Some(state) = app.try_state::<Session>() {
        let mut s = state.0.lock().unwrap();
        s.generation = s.generation.wrapping_add(1);
        s.gate = Gate::default();
        s.url = None;
        if let Some(mut child) = s.child.take() {
            drop(child.stdin.take());
            thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}

fn receive(app: &AppHandle, generation: u64, frame: Frame) -> bool {
    let state = app.state::<Session>();
    let mut s = state.0.lock().unwrap();
    if s.generation != generation {
        return false;
    }
    match frame {
        Frame::Panel { url } => {
            if !panel_url(&url) || s.url.is_some() {
                return false;
            }
            #[cfg(feature = "smoke")]
            if std::env::args_os().skip(1).eq(["--waza-session-test"]) {
                if std::fs::write("panel-once.tmp", &url).is_err() {
                    return false;
                }
            }
            s.url = Some(url);
            note("panel ready");
        }
        Frame::Lease {
            hwnd,
            target_ref,
            at_ms,
        } => {
            let before = s.gate.lease.is_some();
            s.gate.lease = Window::foreground()
                .filter(|w| {
                    w.raw == hwnd
                        && uuid(&target_ref)
                        && now().checked_sub(at_ms).is_some_and(|age| age < LEASE)
                })
                .map(|w| (target_ref, w, at_ms));
            if before != s.gate.lease.is_some() {
                note(if before { "lease off" } else { "lease on" })
            }
        }
        Frame::Submit { hwnd, event, text } => {
            let Some(w) = Window::foreground().filter(|w| w.raw == hwnd) else {
                return true;
            };
            let Some(at) = s.gate.accept(&event, w, now()) else {
                note("guard rejected");
                return true;
            };
            if s.paused || text.trim().is_empty() {
                note("paused or empty");
                return true;
            }
            drop(s);
            let prefs = waza_library::prefs(app);
            if !prefs.enabled || !prefs.codex {
                return true;
            }
            let Some(hit) = quick::resolve(app, &event.session_ref, &text, prefs.edits) else {
                note("no match");
                return true;
            };
            drop(text);
            let s = state.0.lock().unwrap();
            if s.generation != generation
                || s.paused
                || s.gate.target(w, now()) != Some(event.target_ref.as_str())
            {
                return true;
            }
            let Some(asset) = s
                .assets
                .iter()
                .find(|a| a.item == hit.id && a.effect == hit.effect)
            else {
                return true;
            };
            let bytes = asset.bytes.clone();
            let muted = s.muted || prefs.muted;
            drop(s);
            note(&format!(
                "matched edits={} age_ms={}",
                hit.edits,
                now().saturating_sub(at)
            ));
            let a = app.clone();
            thread::spawn(move || {
                let ok = waza::submitted(
                    &a,
                    event.submission_id,
                    event.target_ref,
                    at,
                    w,
                    bytes.as_ref().clone(),
                    muted,
                );
                note(if ok { "completed" } else { "cancelled" });
            });
        }
    }
    true
}

// Raw bytes may be supplied by the cache. Only the current authenticated
// item identity and digest can authorize them. No command here fires a scene.
#[tauri::command]
pub fn waza_cache_session(
    window: WebviewWindow,
    request: tauri::ipc::Request<'_>,
) -> Result<(), ()> {
    allowed(&window)?;
    let id = request
        .headers()
        .get("x-waza-item")
        .and_then(|v| v.to_str().ok())
        .filter(|v| uuid(v))
        .ok_or(())?;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(());
    };
    let effect = quick::authorized_effect(window.app_handle(), id).ok_or(())?;
    if bytes.is_empty()
        || bytes.len() > 33 << 20
        || format!("{:x}", Sha256::digest(bytes)) != effect.sha256
    {
        return Err(());
    }
    let state = window.state::<Session>();
    let mut s = state.0.lock().map_err(|_| ())?;
    let used: usize = s
        .assets
        .iter()
        .filter(|a| a.item != id)
        .map(|a| a.bytes.len())
        .sum();
    if s.space.is_empty() || used + bytes.len() > 96 << 20 {
        return Err(());
    }
    s.assets.retain(|a| a.item != id);
    s.assets.push(Asset {
        item: id.into(),
        effect,
        bytes: Arc::new(bytes.clone()),
    });
    Ok(())
}

fn panel_url(url: &str) -> bool {
    let Some((port, token)) = url
        .strip_prefix("http://127.0.0.1:")
        .and_then(|v| v.split_once('/'))
    else {
        return false;
    };
    port.bytes().all(|c| c.is_ascii_digit())
        && port.parse::<u16>().is_ok_and(|v| v != 0)
        && token.len() == 48
        && token.bytes().all(|c| c.is_ascii_hexdigit())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Launch {
    #[cfg(feature = "smoke")]
    #[serde(default)]
    cli: Option<PathBuf>,
    root: PathBuf,
    #[serde(default)]
    runtime: PathBuf,
    pipe: String,
    session: String,
}
fn allowed(window: &WebviewWindow) -> Result<(), ()> {
    (crate::product_enabled() && window.label() == "main" && window.is_visible().unwrap_or(false))
        .then_some(())
        .ok_or(())
}
#[tauri::command]
pub async fn waza_connect(window: WebviewWindow, mut launch: Launch) -> Result<(), ()> {
    allowed(&window)?;
    let a = window.app_handle().clone();
    launch.runtime = waza_library::runtime().ok_or(())?;
    let p = waza_library::prefs(&a);
    if !p.codex || !p.enabled {
        return Err(());
    }
    tauri::async_runtime::spawn_blocking(move || {
        quick::sync(&a, None).map_err(|_| ())?;
        connect(&a, launch, vec![], p.muted)
    })
    .await
    .map_err(|_| ())?
}
#[tauri::command]
pub fn waza_disconnect(window: WebviewWindow) -> Result<(), ()> {
    allowed(&window)?;
    shutdown(window.app_handle());
    quick::invalidate(&window);
    Ok(())
}
#[tauri::command]
pub fn waza_status(window: WebviewWindow, take: bool) -> Result<serde_json::Value, ()> {
    allowed(&window)?;
    let state = window.state::<Session>();
    let mut s = state.0.lock().map_err(|_| ())?;
    let active = Window::foreground().is_some_and(|w| s.gate.target(w, now()).is_some());
    Ok(
        serde_json::json!({"connected":s.child.is_some(),"bound":active,"muted":if s.child.is_some(){s.muted}else{waza_library::prefs(window.app_handle()).muted},
        "paused":s.paused,"ready":s.url.is_some(),"panel":if take{s.url.take()}else{None}}),
    )
}
pub(super) fn playback(app: &AppHandle, paused: Option<bool>, muted: Option<bool>) {
    let session = app.state::<Session>();
    let mut s = session.0.lock().unwrap();
    if let Some(value) = paused {
        s.paused = value;
    }
    if let Some(value) = muted {
        s.muted = value;
    }
    drop(s);
    if paused == Some(true) || muted == Some(true) {
        waza::stop(app);
    }
}

fn connect(app: &AppHandle, c: Launch, assets: Vec<Asset>, muted: bool) -> Result<(), ()> {
    if !uuid(&c.session) || !uuid(&c.pipe) || !c.runtime.is_absolute() || !c.root.is_absolute() {
        return Err(());
    }
    let pinned = || waza_catalog::adapter(&c.root, &c.pipe).map_err(|_| ());
    #[cfg(not(feature = "smoke"))]
    let mut child = pinned()?;
    #[cfg(feature = "smoke")]
    let mut child =
        if cfg!(debug_assertions) && std::env::args_os().skip(1).eq(["--waza-session-test"]) {
            use std::{
                os::windows::process::CommandExt,
                process::{Command, Stdio},
            };
            Command::new(c.cli.as_ref().filter(|v| v.is_absolute()).ok_or(())?)
                .args(["prompt-submit", "host", &c.pipe])
                .current_dir(&c.root)
                .creation_flags(0x08000000)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| ())?
        } else {
            pinned()?
        };
    let input = serde_json::json!({"session":c.session,"runtime":c.runtime});
    writeln!(child.stdin.as_mut().ok_or(())?, "{input}").map_err(|_| ())?;
    let stdout = child.stdout.take().ok_or(())?;
    shutdown(app);
    let state = app.state::<Session>();
    let mut s = state.0.lock().unwrap();
    if s.child.is_some() {
        drop(child.stdin.take());
        thread::spawn(move || {
            let _ = child.wait();
        });
        return Err(());
    }
    let generation = s.generation;
    s.child = Some(child);
    if !assets.is_empty() {
        s.assets = assets;
    }
    s.muted = muted;
    s.gate.session = c.session;
    drop(s);
    let watcher = app.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(std::time::Duration::from_secs(35));
            let state = watcher.state::<Session>();
            {
                let s = state.0.lock().unwrap();
                if s.generation != generation || s.child.is_none() {
                    break;
                }
            }
            if quick::sync(&watcher, None).is_err() {
                let mut s = state.0.lock().unwrap();
                if s.generation == generation {
                    s.gate = Gate::default();
                    if let Some(child) = s.child.as_mut() {
                        drop(child.stdin.take());
                    }
                }
                break;
            }
        }
    });
    let a = app.clone();
    thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut buf = Vec::new();
            if reader
                .by_ref()
                .take(3 << 20)
                .read_until(b'\n', &mut buf)
                .is_err()
                || buf.last() != Some(&b'\n')
            {
                break;
            }
            let Ok(frame) = serde_json::from_slice(&buf) else {
                break;
            };
            drop(buf);
            if !receive(&a, generation, frame) {
                break;
            }
        }
        note("reader ended");
        let state = a.state::<Session>();
        let mut s = state.0.lock().unwrap();
        if s.generation == generation {
            s.gate = Gate::default();
            s.url = None;
            if let Some(mut child) = s.child.take() {
                drop(child.stdin.take());
                let _ = child.wait();
            }
        }
    });
    Ok(())
}

#[cfg(feature = "smoke")]
pub fn smoke(mut context: tauri::Context<tauri::Wry>) {
    use crate::{Desktop, quick::Panel, waza::Player};
    use std::time::{Duration, Instant};
    #[derive(Deserialize)]
    struct Test {
        launch: Launch,
        pack: PathBuf,
        digest: String,
        item: String,
        muted: bool,
    }
    let Ok(config) = std::fs::read("session-input.tmp") else {
        return;
    };
    let Ok(t) = serde_json::from_slice::<Test>(&config) else {
        return;
    };
    let bytes = std::fs::read(t.pack).unwrap_or_default();
    if bytes.is_empty()
        || bytes.len() > 33 << 20
        || format!("{:x}", Sha256::digest(&bytes)) != t.digest
    {
        return;
    }
    let asset = Asset {
        item: t.item,
        effect: Effect {
            id: "smoke".into(),
            version: 1,
            sha256: t.digest,
        },
        bytes: Arc::new(bytes),
    };
    context.config_mut().app.windows.clear();
    context.config_mut().identifier.push_str(".waza-session");
    let dir = std::env::current_dir().unwrap().join("test-state");
    std::fs::create_dir_all(&dir).unwrap();
    let app = tauri::Builder::default()
        .manage(Arc::new(Desktop::local(dir)))
        .manage(Session::default())
        .manage(crate::waza_pair::Pairing::default())
        .manage(Panel::default())
        .manage(Player::default())
        .invoke_handler(tauri::generate_handler![
            quick::quick_active, crate::waza_pair::waza_pair,
            quick::quick_load,
            quick::quick_finish,
            quick::quick_search,
            waza::waza_show,
            waza::waza_data,
            waza::waza_end,
            waza::waza_frame
        ])
        .setup(move |app| {
            let a = app.handle().clone();
            thread::spawn(move || {
                note("starting");
                if connect(&a, t.launch, vec![asset], t.muted).is_err() {
                    note("client failed");
                    a.exit(1);
                    return;
                }
                if let Err(why) = quick::warm(&a) {
                    note(&format!("quick unavailable {why}"));
                    a.exit(2);
                    return;
                }
                note("ready Alt+W");
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(870)
                    && !std::path::Path::new("stop.test").exists()
                {
                    thread::sleep(Duration::from_millis(300));
                    let state = a.state::<Session>();
                    let mut s = state.0.lock().unwrap();
                    if s.child.is_none() {
                        break;
                    }
                    s.paused = std::path::Path::new("pause.test").exists();
                    s.muted = t.muted || std::path::Path::new("mute.test").exists();
                }
                a.exit(0);
            });
            Ok(())
        })
        .build(context)
        .expect("isolated Waza session");
    app.run(|a, event| match event {
        tauri::RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        tauri::RunEvent::Exit => {
            shutdown(a);
            quick::shutdown(a);
            note("stopped")
        }
        _ => {}
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_local_route() {
        let route = format!("http://127.0.0.1:3456/{}", "a".repeat(48));
        assert!(panel_url(&route));
        for bad in [
            route.replace("3456", "65536"),
            route.replace("3456", "0"),
            route.replace("3456", "1@localhost:3"),
            format!("{route}?"),
            route.replace("127.0.0.1", "localhost"),
        ] {
            assert!(!panel_url(&bad));
        }
    }

    #[test]
    fn ordering_and_lease() {
        let win = Window::test_identity(20);
        let mut gate = Gate {
            session: "s".into(),
            lease: Some(("activation".into(), win, 1000)),
            ..Default::default()
        };
        let mut e = Event {
            source: "codex-desktop".into(),
            version: 1,
            kind: "PromptSubmitted".into(),
            session_ref: "s".into(),
            target_ref: "activation".into(),
            submitted_at: "1970-01-01T00:00:01Z".into(),
            submission_id: "11111111-2222-4333-8444-555555555555".into(),
            matching: "local_text".into(),
        };
        assert_eq!(gate.accept(&e, win, 1010), Some(1000));
        assert!(gate.accept(&e, win, 1010).is_none());
        e.submission_id = "aaaaaaaa-2222-4333-8444-555555555555".into();
        e.submitted_at = "1970-01-01T00:00:00.900Z".into();
        assert!(gate.accept(&e, win, 1010).is_none());
        e.submitted_at = "1970-01-01T00:00:01.100Z".into();
        assert!(gate.accept(&e, win, 1240).is_none());
        assert!(gate.accept(&e, Window::test_identity(21), 1100).is_none());
        gate.lease = Some(("activation".into(), win, 3100));
        assert!(gate.accept(&e, win, 3100).is_none());
        e.submitted_at = "1970-01-01T00:00:03.100Z".into();
        e.target_ref = "stale".into();
        assert!(gate.accept(&e, win, 3100).is_none());
        e.target_ref = "activation".into();
        e.source = "codex-cli".into();
        assert!(gate.accept(&e, win, 3100).is_none());
        e.source = "codex-desktop".into();
        e.session_ref = "other".into();
        assert!(gate.accept(&e, win, 3100).is_none());
    }
}
