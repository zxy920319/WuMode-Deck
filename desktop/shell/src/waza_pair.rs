//! Same-PC Hub copy receipts. No playback command, prompt text, clipboard
//! reader or window identity is available on this transport.
use crate::quick;
use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, OsRng, Payload, rand_core::RngCore},
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, WebviewWindow};
use uuid::Uuid;
use wumode_core::{tools::onboarding::Result, waza::Library};

const HOST: &str = "127.0.0.1:27431";
const PATH: &str = "/v1/waza/copy";
const STOP: u8 = 0;
const WAIT: u8 = 1;
const PAIRED: u8 = 2;
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn canonical(s: &str) -> bool {
    Uuid::parse_str(s).is_ok_and(|v| v.to_string() == s)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    pair: String,
    iv: String,
    data: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    kind: String,
    origin: String,
    workspace_id: String,
    nonce: String,
    seq: u64,
    at: u64,
    #[serde(default, deserialize_with = "required")]
    id: Option<String>,
    #[serde(default, deserialize_with = "required")]
    version: Option<u64>,
}
// A missing field and explicit null are distinct on the wire.
fn required<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}
#[derive(Serialize, Deserialize)]
struct Registration {
    origin: String,
    space: String,
    device: String,
    pair: String,
    key: [u8; 32],
    seq: u64,
}
struct Channel {
    saved: Option<(std::path::PathBuf, Registration)>,
    origin: String,
    space: String,
    pair: String,
    key: Aes256Gcm,
    until: Instant,
    expires: u64,
    seq: u64,
    seen: HashSet<String>,
    ivs: HashSet<[u8; 12]>,
    last: Option<Instant>,
}
impl Channel {
    fn new(origin: String, space: String) -> (Self, String) {
        let key = Aes256Gcm::generate_key(&mut OsRng);
        let pair = Uuid::new_v4().to_string();
        let code = format!("waza1.{pair}.{}", URL_SAFE_NO_PAD.encode(key));
        (
            Self {
                saved: None,
                origin,
                space,
                pair,
                key: Aes256Gcm::new(&key),
                until: Instant::now() + Duration::from_secs(60),
                expires: now() + 60000,
                seq: 0,
                seen: HashSet::new(),
                ivs: HashSet::new(),
                last: None,
            },
            code,
        )
    }
    fn live(&self) -> bool {
        self.seq > 0 || (Instant::now() < self.until && now() < self.expires)
    }
    fn receive(&mut self, bytes: &[u8], library: &mut Library) -> Option<Vec<u8>> {
        let packet: Envelope = serde_json::from_slice(bytes).ok()?;
        if packet.pair != self.pair || !self.live() {
            return None;
        }
        let iv: [u8; 12] = STANDARD.decode(packet.iv).ok()?.try_into().ok()?;
        let aad = format!("waza1/{}/request", self.pair);
        let plain = self
            .key
            .decrypt(
                Nonce::from_slice(&iv),
                Payload {
                    aad: aad.as_bytes(),
                    msg: &STANDARD.decode(packet.data).ok()?,
                },
            )
            .ok()?;
        let r: Request = serde_json::from_slice(&plain).ok()?;
        if r.origin != self.origin
            || r.workspace_id != self.space
            || !canonical(&r.nonce)
            || r.at.abs_diff(now()) > 5000
            || r.seq <= self.seq
            || r.seq > 9_007_199_254_740_991
            || self.seen.contains(&r.nonce)
            || self.ivs.contains(&iv)
        {
            return None;
        }
        let item = match (self.seq, r.kind.as_str(), r.id.as_deref(), r.version) {
            (0, "pair", None, None) if r.seq == 1 => None,
            (0, _, _, _) => return None,
            (_, "clear", None, None) => None,
            (_, "copy", Some(id), Some(v @ 1..=9_007_199_254_740_991)) if canonical(id) => {
                Some((id, v))
            }
            _ => return None,
        };
        // One serial receiver reserves a request before touching shared state.
        if let Some((dir, reg)) = &mut self.saved {
            reg.seq = r.seq;
            wumode_core::waza::set_browser_key(dir, Some(&serde_json::to_vec(reg).ok()?)).ok()?;
        }
        // The persisted monotonic counter prevents replay even after restart.
        if self.seen.len() >= 2048 {
            self.seen.clear();
            self.ivs.clear();
        }
        self.seq = r.seq;
        self.seen.insert(r.nonce.clone());
        self.ivs.insert(iv);
        if r.kind != "pair" {
            let at = Instant::now();
            if !library.copied(&self.space, item, None, at) {
                // Even a version mismatch after a successful authenticated copy
                // must not carry forward a previous fuzzy candidate.
                library.copied(&self.space, None, None, at);
                self.last = Some(at);
                return None;
            }
            self.last = Some(at);
        }
        let receipt=serde_json::to_vec(&serde_json::json!({"ok":true,"origin":self.origin,"workspace_id":self.space,"nonce":r.nonce,"seq":r.seq,"persistent":true})).ok()?;
        let aad = format!("waza1/{}/receipt", self.pair);
        let mut iv = [0; 12];
        OsRng.fill_bytes(&mut iv);
        if !self.ivs.insert(iv) {
            return None;
        }
        let data = self
            .key
            .encrypt(
                Nonce::from_slice(&iv),
                Payload {
                    aad: aad.as_bytes(),
                    msg: &receipt,
                },
            )
            .ok()?;
        serde_json::to_vec(&Envelope {
            pair: self.pair.clone(),
            iv: STANDARD.encode(iv),
            data: STANDARD.encode(data),
        })
        .ok()
    }
}
enum Http<'a> {
    More,
    Preflight,
    Post(&'a [u8]),
}
fn parse<'a>(raw: &'a [u8], origin: &str) -> Option<Http<'a>> {
    let mut headers = [httparse::EMPTY_HEADER; 48];
    let mut req = httparse::Request::new(&mut headers);
    let httparse::Status::Complete(n) = req.parse(raw).ok()? else {
        return Some(Http::More);
    };
    if req.path != Some(PATH) || req.version != Some(1) {
        return None;
    }
    let mut names = HashSet::new();
    for h in req.headers.iter() {
        let name = h.name.to_ascii_lowercase();
        if matches!(
            name.as_str(),
            "authorization" | "cookie" | "transfer-encoding" | "expect" | "proxy-authorization"
        ) || !names.insert(name)
        {
            return None;
        }
    }
    let get = |key: &str| {
        req.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(key))
            .and_then(|h| std::str::from_utf8(h.value).ok())
    };
    if get("Host") != Some(HOST) || get("Origin") != Some(origin) {
        return None;
    }
    match req.method? {
        "OPTIONS"
            if n == raw.len()
                && get("Access-Control-Request-Method") == Some("POST")
                && get("Access-Control-Request-Headers")?.eq_ignore_ascii_case("content-type")
                && get("Content-Length").unwrap_or("0") == "0" =>
        {
            Some(Http::Preflight)
        }
        "POST"
            if get("Content-Type")?.eq_ignore_ascii_case("application/json")
                && get("Referer").is_none() =>
        {
            let len = get("Content-Length")?.parse::<usize>().ok()?;
            if !(1..=4096).contains(&len) || raw.len() > n + len {
                return None;
            }
            Some(if raw.len() == n + len {
                Http::Post(&raw[n..])
            } else {
                Http::More
            })
        }
        _ => None,
    }
}
fn serve(
    mut stream: TcpStream,
    origin: &str,
    mut post: impl FnMut(&[u8]) -> Option<Vec<u8>>,
) -> Option<()> {
    // Accepted Winsock sockets inherit the listener’s nonblocking mode.
    stream.set_nonblocking(false).ok()?;
    let deadline = Instant::now() + Duration::from_millis(400);
    stream
        .set_write_timeout(Some(Duration::from_millis(150)))
        .ok()?;
    let mut buf = [0; 8192];
    let mut n = 0;
    let (status, body) = loop {
        stream
            .set_read_timeout(Some(deadline.checked_duration_since(Instant::now())?))
            .ok()?;
        let count = stream.read(&mut buf[n..]).ok()?;
        if count == 0 {
            return None;
        }
        n += count;
        match parse(&buf[..n], origin)? {
            Http::More => continue,
            Http::Preflight => break ("204 No Content", Vec::new()),
            Http::Post(bytes) => break ("200 OK", post(bytes)?),
        }
    };
    write!(stream,"HTTP/1.1 {status}\r\nConnection: close\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: {origin}\r\nVary: Origin\r\nAccess-Control-Allow-Methods: POST\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Private-Network: true\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",body.len()).ok()?;
    stream.write_all(&body).ok()
}

#[derive(Default)]
pub struct Pairing(Mutex<Option<Job>>);
struct Job {
    state: Arc<AtomicU8>,
    worker: thread::JoinHandle<()>,
}
fn stop(slot: &mut Option<Job>) {
    if let Some(job) = slot.take() {
        job.state.store(STOP, SeqCst);
        let _ = job.worker.join();
    }
}
pub fn shutdown(app: &AppHandle) {
    if let Some(p) = app.try_state::<Pairing>() {
        stop(&mut p.0.lock().unwrap())
    }
}
pub fn resume(app: &AppHandle) {
    let Some(p) = app.try_state::<Pairing>() else {
        return;
    };
    let Ok(mut slot) = p.0.try_lock() else { return };
    if slot
        .as_ref()
        .is_some_and(|job| job.state.load(SeqCst) != STOP)
    {
        return;
    }
    stop(&mut slot);
    let dir = app.state::<Arc<crate::Desktop>>().dir.clone();
    let Ok(Some(bytes)) = wumode_core::waza::browser_key(&dir) else {
        return;
    };
    let Ok(r) = serde_json::from_slice::<Registration>(&bytes) else {
        return;
    };
    if quick::catalog(app, |c| {
        if r.seq == 0
            || c.snapshot.origin() != Some(&r.origin)
            || c.snapshot.workspace() != r.space
            || c.snapshot.device() != Some(&r.device)
        {
            return Err("changed");
        }
        Ok(())
    })
    .is_err()
    {
        return;
    }
    let Ok(listener) = TcpListener::bind(HOST) else {
        return;
    };
    if listener.set_nonblocking(true).is_err() {
        return;
    }
    let (mut channel, _) = Channel::new(r.origin.clone(), r.space.clone());
    channel.pair = r.pair.clone();
    channel.seq = r.seq;
    channel.key = Aes256Gcm::new((&r.key).into());
    channel.saved = Some((dir, r));
    let state = Arc::new(AtomicU8::new(PAIRED));
    let flag = state.clone();
    let a = app.clone();
    let worker = thread::spawn(move || run(a, flag, channel, listener));
    *slot = Some(Job { state, worker });
}
fn run(app: AppHandle, state: Arc<AtomicU8>, mut channel: Channel, listener: TcpListener) {
    let origin = channel.origin.clone();
    let mut refresh = Instant::now();
    while state.load(SeqCst) != STOP && channel.live() {
        if refresh.elapsed() >= Duration::from_secs(30) {
            refresh = Instant::now();
            let a = app.clone();
            let s = state.clone();
            let space = channel.space.clone();
            thread::spawn(move || {
                if s.load(SeqCst) != STOP
                    && quick::sync(&a, None).is_ok_and(|current| current != space)
                {
                    s.store(STOP, SeqCst);
                }
            });
        }
        match listener.accept() {
            Ok((socket, peer)) if peer.ip().is_loopback() => {
                serve(socket, &origin, |data| {
                    quick::catalog(&app, |c| {
                        if state.load(SeqCst) == STOP
                            || c.snapshot.origin() != Some(&origin)
                            || c.snapshot.workspace() != channel.space
                            || channel
                                .saved
                                .as_ref()
                                .is_none_or(|(_, r)| c.snapshot.device() != Some(&r.device))
                        {
                            return Err("changed");
                        }
                        let result = channel.receive(data, &mut c.library).ok_or("rejected")?;
                        let _ = state.compare_exchange(WAIT, PAIRED, SeqCst, SeqCst);
                        crate::waza_session::note(if channel.seq == 1 {
                            "hub paired"
                        } else {
                            "hub registered"
                        });
                        Ok(result)
                    })
                    .ok()
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20))
            }
            _ => break,
        }
    }
    if let Some(at) = channel.last {
        let _ = quick::catalog(&app, |c| {
            c.library.forget_copy(at);
            Ok(())
        });
    }
    state.store(STOP, SeqCst);
}
#[tauri::command]
pub async fn waza_pair(
    window: WebviewWindow,
    action: String,
    epoch: u64,
) -> Result<(u8, String, String)> {
    if quick::quick_active(window.clone()) != Some(epoch) {
        return Err("closed");
    }
    let app = window.app_handle();
    let p = app.state::<Pairing>();
    let mut slot = p.0.lock().map_err(|_| "closed")?;
    if action == "status" {
        return Ok((
            slot.as_ref().map_or(STOP, |j| j.state.load(SeqCst)),
            String::new(),
            String::new(),
        ));
    }
    let dir = app.state::<Arc<crate::Desktop>>().dir.clone();
    if action == "stop" {
        stop(&mut slot);
        wumode_core::waza::set_browser_key(&dir, None).map_err(|_| "storage")?;
        return Ok((STOP, String::new(), String::new()));
    }
    if action != "start" || !window.is_focused().unwrap_or(false) {
        return Err("closed");
    }
    let (origin, space, device) = quick::catalog(app, |c| {
        let origin = c
            .snapshot
            .origin()
            .filter(|o| o.starts_with("https://"))
            .ok_or("origin")?;
        Ok((
            origin.to_owned(),
            c.snapshot.workspace().to_owned(),
            c.snapshot.device().ok_or("device")?.to_owned(),
        ))
    })?;
    stop(&mut slot);
    let listener = TcpListener::bind(HOST).map_err(|_| "port")?;
    listener.set_nonblocking(true).map_err(|_| "port")?;
    let (mut channel, code) = Channel::new(origin.clone(), space.clone());
    let key = URL_SAFE_NO_PAD
        .decode(code.rsplit('.').next().unwrap())
        .map_err(|_| "key")?
        .try_into()
        .map_err(|_| "key")?;
    wumode_core::waza::set_browser_key(&dir, None).map_err(|_| "storage")?;
    channel.saved = Some((
        dir,
        Registration {
            origin: origin.clone(),
            space,
            device,
            pair: channel.pair.clone(),
            key,
            seq: 0,
        },
    ));
    let state = Arc::new(AtomicU8::new(WAIT));
    let flag = state.clone();
    let a = app.clone();
    let worker = thread::Builder::new()
        .name("waza-pair".into())
        .spawn(move || run(a, flag, channel, listener))
        .map_err(|_| "port")?;
    *slot = Some(Job { state, worker });
    Ok((WAIT, code, origin))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use wumode_core::waza::{Effect, Prompt, Resolution};
    const O: &str = "https://hub.example";
    const W: &str = "00000000-0000-4000-8000-000000000001";
    const A: &str = "00000000-0000-4000-8000-000000000002";
    const B: &str = "00000000-0000-4000-8000-000000000003";
    const BODY: &str = "check a synthetic proposal before use";
    const EDIT: &str = "check a synthetic proposal before USX\nadditional material";
    fn library() -> Library {
        let mut l = Library::default();
        assert!(l.replace(
            W,
            vec![
                Prompt {
                    id: A.into(),
                    version: 1,
                    body: BODY.into(),
                    effect: Some(Effect {
                        id: A.into(),
                        version: 1,
                        sha256: "a".repeat(64)
                    })
                },
                Prompt {
                    id: B.into(),
                    version: 1,
                    body: "unbound".into(),
                    effect: None
                }
            ]
        ));
        l
    }
    fn hit(l: &mut Library, msg: &str) -> bool {
        matches!(
            l.resolve(W, "verified", msg, true, Instant::now()),
            Resolution::Matched(_)
        )
    }
    fn message(seq: u64) -> Value {
        let mut m = json!({"kind":"pair","origin":O,"workspace_id":W,"nonce":Uuid::new_v4().to_string(),"seq":seq,"at":now()});
        if seq > 1 {
            m["kind"] = json!("copy");
            m["id"] = json!(A);
            m["version"] = json!(1)
        }
        m
    }
    fn seal(c: &Channel, m: &Value) -> Vec<u8> {
        let mut iv = [0; 12];
        OsRng.fill_bytes(&mut iv);
        let aad = format!("waza1/{}/request", c.pair);
        let data = c
            .key
            .encrypt(
                Nonce::from_slice(&iv),
                Payload {
                    aad: aad.as_bytes(),
                    msg: &serde_json::to_vec(m).unwrap(),
                },
            )
            .unwrap();
        serde_json::to_vec(&Envelope {
            pair: c.pair.clone(),
            iv: STANDARD.encode(iv),
            data: STANDARD.encode(data),
        })
        .unwrap()
    }
    #[test]
    fn only_expected_host_preflight_and_post() {
        let base = format!("{PATH} HTTP/1.1\r\nHost: {HOST}\r\nOrigin: {O}\r\n");
        let pre = format!(
            "OPTIONS {base}Access-Control-Request-Method: POST\r\nAccess-Control-Request-Headers: content-type\r\n\r\n"
        );
        assert!(matches!(parse(pre.as_bytes(), O), Some(Http::Preflight)));
        let post =
            format!("POST {base}Content-Type: application/json\r\nContent-Length: 2\r\n\r\n{{}}");
        assert!(matches!(parse(post.as_bytes(), O), Some(Http::Post(b"{}"))));
        for wrong in [
            pre.replace("content-type", "authorization"),
            post.replace(HOST, "localhost"),
            post.replace(O, "null"),
            post.replace(PATH, "/"),
            post.replace("Content-Type", "Cookie: x\r\nContent-Type"),
            post.replace("Origin", "Origin: null\r\nOrigin"),
            post + "x",
        ] {
            assert!(parse(wrong.as_bytes(), O).is_none());
        }
    }
    #[test]
    fn restricted_one_time_pair_and_replay() {
        let (mut c, _) = Channel::new(O.into(), W.into());
        let mut l = library();
        let data = seal(&c, &message(1));
        assert!(c.receive(&seal(&c, &message(2)), &mut l).is_none());
        assert!(c.receive(&data, &mut l).is_some());
        assert!(c.receive(&data, &mut l).is_none());
        for (field, val) in [
            ("origin", json!("https://other.example")),
            ("workspace_id", json!(B)),
            ("window", json!(1)),
            ("at", json!(now() - 6000)),
            ("version", Value::Null),
        ] {
            let mut m = message(2);
            m[field] = val;
            assert!(c.receive(&seal(&c, &m), &mut l).is_none());
        }
        let (mut other, _) = Channel::new(O.into(), W.into());
        other.pair = c.pair.clone();
        let mut m = message(2);
        assert!(c.receive(&seal(&other, &m), &mut l).is_none());
        let copy = seal(&c, &m);
        assert!(c.receive(&copy, &mut l).is_some());
        assert!(hit(&mut l, EDIT));
        assert!(c.receive(&copy, &mut l).is_none());
        m["seq"] = json!(3);
        assert!(c.receive(&seal(&c, &m), &mut l).is_none());
        c.until = Instant::now();
        assert!(c.receive(&seal(&c, &message(3)), &mut l).is_some());
        assert!(hit(&mut l, EDIT));
    }
    #[test]
    fn replace_suppress_revoke_and_preserve_newer_picker_copy() {
        let (mut c, _) = Channel::new(O.into(), W.into());
        let mut l = library();
        assert!(!hit(&mut l, EDIT));
        assert!(hit(&mut l, &format!("{BODY}\nnotes")));
        for seq in 1..=7 {
            let mut m = message(seq);
            if seq == 3 {
                m["id"] = json!(B)
            }
            if seq == 5 {
                m["version"] = json!(2)
            }
            if seq == 7 {
                m["kind"] = json!("clear");
                m.as_object_mut().unwrap().remove("id");
                m.as_object_mut().unwrap().remove("version");
            }
            assert_eq!(c.receive(&seal(&c, &m), &mut l).is_some(), seq != 5);
            if seq > 1 && seq % 2 == 1 {
                assert!(!hit(&mut l, EDIT));
                assert!(!hit(&mut l, BODY));
            }
        }
        l.forget_copy(c.last.unwrap());
        assert!(hit(&mut l, BODY));
        let at = Instant::now();
        assert!(l.copied(W, Some((A, 1)), None, at));
        l.forget_copy(at - Duration::from_secs(1));
        assert!(hit(&mut l, EDIT));
    }
    #[test]
    fn registration_survives_restart_without_replay() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let (mut c, code) = Channel::new(O.into(), W.into());
        let key = URL_SAFE_NO_PAD
            .decode(code.rsplit('.').next().unwrap())
            .unwrap()
            .try_into()
            .unwrap();
        c.saved = Some((
            dir.into(),
            Registration {
                origin: O.into(),
                space: W.into(),
                device: A.into(),
                pair: c.pair.clone(),
                key,
                seq: 0,
            },
        ));
        let mut l = library();
        c.receive(&seal(&c, &message(1)), &mut l).unwrap();
        let packet = seal(&c, &message(2049));
        c.receive(&packet, &mut l).unwrap();
        drop(c);
        let saved = wumode_core::waza::browser_key(dir).unwrap().unwrap();
        let r: Registration = serde_json::from_slice(&saved).unwrap();
        let (mut resumed, _) = Channel::new(r.origin, r.space);
        resumed.pair = r.pair;
        resumed.key = Aes256Gcm::new((&r.key).into());
        resumed.seq = r.seq;
        resumed.until = Instant::now();
        assert!(resumed.receive(&packet, &mut l).is_none());
        resumed
            .receive(&seal(&resumed, &message(2050)), &mut l)
            .unwrap();
        wumode_core::waza::set_browser_key(dir, None).unwrap();
        assert!(wumode_core::waza::browser_key(dir).unwrap().is_none());
    }
    // Explicit, isolated interoperability run. No project data or real secret.
    #[test]
    #[ignore = "requires WAZA_WEB_MODULE=file:///.../apps/web/src/waza-local.ts and Node 24+"]
    fn actual_hub_module_over_loopback() {
        use std::process::{Command, Stdio};
        let (mut c, code) = Channel::new(O.into(), W.into());
        let mut l = library();
        let listener = TcpListener::bind(HOST).unwrap();
        listener.set_nonblocking(true).unwrap();
        let mut child=Command::new("node").args(["--input-type=module","-e",r#"
            import {readFileSync} from "node:fs";
            const {LocalDeck}=await import(process.env.WAZA_WEB_MODULE);
            const [code,origin,ws,id]=JSON.parse(readFileSync(0,'utf8'));
            globalThis.location=new URL(origin);
            globalThis.isSecureContext=true;
            const f=fetch;
            globalThis.fetch=(url,options)=>f(url,{...options,headers:{...options.headers,Origin:origin}});
            const deck=await LocalDeck.connect(code,ws);
            await deck.copied({kind:'copy',id,version:1});
            await deck.copied({kind:'clear'});
            deck.close();
        "#]).stdin(Stdio::piped()).spawn().unwrap();
        serde_json::to_writer(child.stdin.take().unwrap(), &[code.as_str(), O, W, A]).unwrap();
        let deadline = Instant::now() + Duration::from_secs(12);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                panic!("timeout")
            }
            if let Ok((socket, _)) = listener.accept() {
                serve(socket, O, |bytes| c.receive(bytes, &mut l)).unwrap();
                if c.seq == 2 {
                    assert!(hit(&mut l, EDIT))
                }
            } else {
                thread::sleep(Duration::from_millis(10))
            }
        }
        assert_eq!(c.seq, 3);
        assert!(!hit(&mut l, BODY));
    }
}
