//! User-scoped submission receiver. Raw matcher input belongs only to the
//! reader thread and is never placed on the Tauri event bus or in preferences.
use crate::{
    Desktop, quick,
    waza::{self, Window},
    waza_hook, waza_library,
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
    Ready,
    Lease {
        session_ref: String,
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
    seen: std::collections::HashMap<String, u64>,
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
            || self.seen.contains_key(&e.submission_id)
        {
            return None;
        }
        self.seen.retain(|_, t| at.saturating_sub(*t) < FRESH);
        self.seen.insert(e.submission_id.clone(), stamp);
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
    ready: bool,
    observed: bool,
    pipe: String,
    cleared: bool,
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
        s.cleared = false;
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
pub(super) fn clear_cache(app: &AppHandle) {
    let state = app.state::<Session>();
    let mut s = state.0.lock().unwrap();
    s.assets.clear();
    s.cleared = true;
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
        s.ready = false;
        s.observed = false;
        s.pipe.clear();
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
        Frame::Ready => {
            s.ready = true;
            note("receiver ready");
        }
        Frame::Lease {
            session_ref,
            hwnd,
            target_ref,
            at_ms,
        } => {
            if !uuid(&session_ref) {
                return false;
            }
            s.gate.session = session_ref;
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
            s.observed = true;
            if s.paused || text.trim().is_empty() {
                note("paused or empty");
                return true;
            }
            drop(s);
            let prefs = waza_library::prefs(app);
            if !cfg!(feature = "smoke")
                && waza_hook::active(&app.state::<Arc<Desktop>>().dir).is_none()
            {
                return true;
            }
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
}
fn allowed(window: &WebviewWindow) -> Result<(), ()> {
    (crate::product_enabled() && window.label() == "main" && window.is_visible().unwrap_or(false))
        .then_some(())
        .ok_or(())
}
#[tauri::command]
pub async fn waza_connect(window: WebviewWindow) -> Result<(), &'static str> {
    allowed(&window).map_err(|_| "restricted")?;
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let p = waza_library::prefs(&app);
        if !p.enabled || !p.codex {
            return Err("disabled");
        }
        if waza_library::runtime().is_none() {
            return Err("runtime");
        }
        let d = app.state::<Arc<Desktop>>();
        waza_hook::enable(&d.dir)?;
        app.state::<Session>().0.lock().unwrap().cleared = false;
        Ok(())
    })
    .await
    .map_err(|_| "unavailable")?
}
#[tauri::command]
pub fn waza_disconnect(window: WebviewWindow) -> Result<(), &'static str> {
    allowed(&window).map_err(|_| "restricted")?;
    let app = window.app_handle();
    let result = waza_hook::disable(&app.state::<Arc<Desktop>>().dir);
    shutdown(app);
    waza::stop(app);
    result
}
#[tauri::command]
pub fn waza_status(window: WebviewWindow) -> Result<serde_json::Value, ()> {
    allowed(&window)?;
    let app = window.app_handle();
    let enabled = waza_hook::active(&app.state::<Arc<Desktop>>().dir).is_some();
    let p = waza_library::prefs(app);
    let state = app.state::<Session>();
    let s = state.0.lock().map_err(|_| ())?;
    Ok(
        serde_json::json!({"enabled":enabled,"connected":s.ready,"observed":s.observed,
        "paused":s.paused||!p.enabled||!p.codex,"muted":p.muted,"assets":s.assets.len()}),
    )
}

// The supervisor never installs a hook. A removed rule, revoked preference
// or lost receiver can never turn into a new request for user consent.
pub fn supervise(app: &AppHandle) {
    let a = app.clone();
    thread::spawn(move || {
        let d = a.state::<Arc<Desktop>>();
        let state = a.state::<Session>();
        loop {
            let prefs = waza_library::prefs(&a);
            let running = state.0.lock().unwrap().pipe.clone();
            let reg = if !prefs.enabled || !prefs.codex {
                None
            } else if running.is_empty() {
                waza_hook::resume(&d.dir)
            } else {
                waza_hook::active(&d.dir)
            };
            if !running.is_empty() && reg.as_ref().is_none_or(|r| r.pipe != running) {
                shutdown(&a);
                waza::stop(&a);
            }
            if running.is_empty()
                && let Some(reg) = reg
                && let Some(runtime) = waza_library::runtime()
                && waza_hook::active(&d.dir).is_some_and(|r| r.pipe == reg.pipe)
            {
                let launch = Launch {
                    root: d.dir.clone(),
                    pipe: reg.pipe,
                    runtime,
                    #[cfg(feature = "smoke")]
                    cli: None,
                };
                let _ = connect(&a, launch, vec![], prefs.muted);
            }
            thread::sleep(std::time::Duration::from_secs(3));
        }
    });
}

fn warm_assets(app: &AppHandle, generation: u64) {
    let state = app.state::<Session>();
    let Ok((snap, items)) = quick::catalog(app, |c| {
        Ok((
            c.snapshot.clone(),
            c.library
                .items()
                .filter_map(|row| Some((row.id.clone(), row.effect.clone()?)))
                .collect::<Vec<_>>(),
        ))
    }) else {
        return;
    };
    let d = app.state::<Arc<Desktop>>();
    for (id, effect) in items {
        {
            let s = state.0.lock().unwrap();
            if s.generation != generation || s.cleared || s.space != snap.workspace() {
                return;
            }
            if s.assets.iter().any(|a| a.item == id && a.effect == effect) {
                continue;
            }
            if s.assets.iter().map(|a| a.bytes.len()).sum::<usize>() >= 96 << 20 {
                return;
            }
        }
        let Ok(bytes) = snap.download(&d.dir, &id) else {
            continue;
        };
        if quick::authorized_effect(app, &id).as_ref() != Some(&effect) {
            continue;
        }
        let mut s = state.0.lock().unwrap();
        if s.generation != generation || s.cleared || s.space != snap.workspace() {
            return;
        }
        if s.assets.iter().all(|a| a.item != id)
            && s.assets.iter().map(|a| a.bytes.len()).sum::<usize>() + bytes.len() <= 96 << 20
        {
            s.assets.push(Asset {
                item: id,
                effect,
                bytes: Arc::new(bytes),
            });
        }
    }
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
    if !uuid(&c.pipe) || !c.runtime.is_absolute() || !c.root.is_absolute() {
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
    let input = serde_json::json!({"runtime":c.runtime});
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
    s.pipe = c.pipe;
    drop(s);
    let watcher = app.clone();
    thread::spawn(move || {
        loop {
            let state = watcher.state::<Session>();
            {
                let s = state.0.lock().unwrap();
                if s.generation != generation || s.child.is_none() {
                    break;
                }
            }
            if quick::sync(&watcher, None).is_ok() {
                warm_assets(&watcher, generation);
                thread::sleep(std::time::Duration::from_secs(32));
            } else {
                thread::sleep(std::time::Duration::from_secs(3));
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
            s.ready = false;
            s.observed = false;
            s.pipe.clear();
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
            quick::quick_active,
            crate::waza_pair::waza_pair,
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
    fn receiver_can_roll_over_a_day_and_more_than_1024_messages() {
        let win = Window::test_identity(20);
        let mut gate = Gate::default();
        for n in 0..1030 {
            let at = 1000u64 + n * 86400;
            let session = uuid::Uuid::new_v4().to_string();
            let key = uuid::Uuid::new_v4().to_string();
            let frame = serde_json::json!({"type":"lease","hwnd":20,"session_ref":session,"target_ref":key,"at_ms":at*1000});
            let Frame::Lease {
                session_ref,
                target_ref,
                at_ms,
                ..
            } = serde_json::from_value(frame).unwrap()
            else {
                panic!()
            };
            gate.session = session_ref;
            gate.lease = Some((target_ref, win, at_ms));
            let e = Event {
                source: "codex-desktop".into(),
                version: 1,
                kind: "PromptSubmitted".into(),
                session_ref: session,
                target_ref: key,
                submitted_at: OffsetDateTime::from_unix_timestamp(at as i64)
                    .unwrap()
                    .format(&Rfc3339)
                    .unwrap(),
                submission_id: uuid::Uuid::new_v4().to_string(),
                matching: "local_text".into(),
            };
            assert_eq!(gate.accept(&e, win, at_ms + 1), Some(at_ms));
            assert_eq!(gate.accept(&e, win, at_ms + 1), None);
            assert_eq!(gate.seen.len(), 1);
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
