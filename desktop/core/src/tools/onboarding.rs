//! Project selection never writes a checkout. Only a separate, confirmed
//! directory operation is forwarded to the CLI, which owns config and locks.
use super::{
    bridge::{CLIENT_SHA256, valid},
    package::{Pins, profile},
    process::{Run, environment},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};
pub mod relocation;
pub(crate) mod doctor;
pub mod waza_catalog;
mod project_brief;

pub type Result<T> = std::result::Result<T, &'static str>;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Project {
    pub project_id: String,
    pub workspace_id: String,
    pub device_id: String,
    pub origin: String,
    pub use_device_flag: bool,
    pub business_access: bool,
    pub access_pending: bool,
    #[serde(skip_deserializing)]
    pub name: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Binding {
    pub project_id: String,
    pub origin: String,
}

fn trusted_origin(raw: &str) -> bool {
    url::Url::parse(raw)
        .is_ok_and(|u| u.scheme() == "https" && u.origin().ascii_serialization() == raw)
}

fn clean(raw: &Value) -> Result<&str> {
    raw.as_str()
        .filter(|v| {
            !v.trim().is_empty()
                && v.len() <= 512
                && !v.chars().any(|c| {
                    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
        })
        .ok_or("invalid")
}

// Keep the verifier in native memory and the pinned Client stdin only.
// A poll finishes atomically even if the user cancels while installing a grant.
pub fn pair(
    origin: &str,
    begin: impl FnOnce(&str) -> Result<()>,
    live: impl Fn() -> bool,
) -> Result<String> {
    let home = profile().map_err(|_| "client")?;
    let image = crate::names::cli_image(&home);
    pair_with(&home, &image, origin, begin, live)
}

fn pair_with(
    home: &Path,
    image: &Path,
    origin: &str,
    begin: impl FnOnce(&str) -> Result<()>,
    live: impl Fn() -> bool,
) -> Result<String> {
    use sha2::{Digest, Sha256};
    if !trusted_origin(origin) {
        return Err("origin");
    }
    let cwd = tempfile::tempdir().map_err(|_| "directory")?;
    let client = Client::pinned(home, image.to_owned(), cwd.path())?;
    let secret = crate::model_settings::assistant::random::<32>().map_err(|_| "client")?;
    let challenge = format!("{:x}", Sha256::digest(secret));
    let mut start = Some(begin);
    let deadline = std::time::Instant::now() + Duration::from_secs(300);
    while live() {
        if std::time::Instant::now() >= deadline {
            return Err("timeout");
        }
        let out = client
            .run(&["connect", origin, "--deck-poll"], &secret, 25)
            .map_err(|_| "exchange")?;
        if out.code != 0 || out.diagnostics != 0 {
            return Err("exchange");
        }
        let reply: Value = serde_json::from_slice(&out.stdout).map_err(|_| "client")?;
        if reply["pending"] != true {
            return reply["device_id"]
                .as_str()
                .filter(|v| valid(v))
                .map(str::to_owned)
                .ok_or("exchange");
        }
        if !live() {
            break;
        }
        if let Some(open) = start.take() {
            open(&challenge)?;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Err("cancelled")
}

#[cfg(test)]
fn invoke_at(home: &Path, thread: &str, cwd: &Path, args: &[&str]) -> Result<Value> {
    Client::new(home, thread, cwd)?.invoke(args)
}

// Keep the verified image and directory pinned for one operation. Each
// command still starts the CLI and checks live credentials independently.
pub(super) struct Client<'a> {
    _pins: Pins,
    image: PathBuf,
    cwd: &'a Path,
    env: BTreeMap<String, String>,
}

impl<'a> Client<'a> {
    pub(super) fn new(home: &Path, thread: &str, cwd: &'a Path) -> Result<Self> {
        let mut client = Self::pinned(home, crate::names::cli_image(home), cwd)?;
        client.env.insert("CODEX_THREAD_ID".into(), thread.into());
        Ok(client)
    }

    fn pinned(home: &Path, image: PathBuf, cwd: &'a Path) -> Result<Self> {
        let mut pins = Pins::default();
        pins.file(&image, CLIENT_SHA256).map_err(|_| "client")?;
        pins.dir(cwd).map_err(|_| "directory")?;
        Ok(Self {
            _pins: pins,
            image,
            cwd,
            env: environment(home).map_err(|_| "client")?,
        })
    }

    pub(super) fn run(
        &self,
        args: &[&str],
        input: &[u8],
        seconds: u64,
    ) -> Result<super::process::Output> {
        Run {
            image: &self.image,
            cwd: self.cwd,
            env: self.env.clone(),
            args,
            input,
            single_process: false,
            timeout: Duration::from_secs(seconds),
        }
        .execute(|_| Ok(()), || true)
        .map_err(|_| "unavailable")
    }

    fn local(thread: &str, cwd: &'a Path) -> Result<Self> {
        Self::new(&profile().map_err(|_| "client")?, thread, cwd)
    }

    fn catalog(&self) -> Result<Catalog> {
        let mut v=self.invoke(&["projects","--catalog"])?;
        Ok(Catalog {
            routes:parse_routes(v["routes"].take())?,
            failures:serde_json::from_value(v["failures"].take()).map_err(|_|"invalid")?,
        })
    }

    fn projects(&self) -> Result<Vec<Project>> {
        let live=self.catalog()?;
        if live.routes.is_empty(){return Err(missing_reason(&live.failures,None))}
        Ok(live.routes)
    }

    fn binding(&self) -> Result<Option<Binding>> {
        let result = self.invoke(&["init", "--show-binding"])?;
        match result["status"].as_str() {
            Some("unbound") => Ok(None),
            Some("bound") => {
                let project_id = clean(&result["project_id"])?;
                let origin = clean(&result["hub_url"])?;
                if !valid(project_id) || !trusted_origin(origin) {
                    return Err("invalid");
                }
                Ok(Some(Binding {
                    project_id: project_id.into(),
                    origin: origin.into(),
                }))
            }
            _ => Err("changed"),
        }
    }

    fn invoke(&self, args: &[&str]) -> Result<Value> {
        parse_reply(self.run(args, b"", 45)?)
    }
}

fn parse_reply(out: super::process::Output) -> Result<Value> {
    if out.code != 0
        && let Some(reason) = out.hub_error
    {
        return Err(reason);
    }
    crate::unique::check(&out.stdout).map_err(|_| "invalid")?;
    let value: Value = serde_json::from_slice(&out.stdout).map_err(|_| "unsupported")?;
    if out.code == 0 && out.diagnostics == 0 {
        return Ok(value);
    }
    Err(match value["status"].as_str() {
        Some("offline") => "offline",
        Some("binding_changed" | "binding_exists" | "invalid_config") => "changed",
        Some("active_ticket" | "active_execution" | "active_execution_unknown") => "active",
        Some("missing_scopes" | "denied" | "unauthorized") => "restricted",
        Some("credential_inactive") => "inactive",
        Some("access_pending") => "pending",
        _ => "unavailable",
    })
}

pub fn thread() -> Result<String> {
    crate::model_settings::assistant::id().map_err(|_| "client")
}

// Use only the independently authorized CLI slot matching the local delegation.
// Never fall back to a checkout, a different device, or a broader audience.
pub(crate) fn context_preview(t: crate::delegation::Target, budget: usize) -> Result<Vec<u8>> {
    use super::proposal::uuid;
    let thread = thread()?;
    let tmp = tempfile::tempdir().map_err(|_| "directory")?;
    let client = Client::local(&thread, tmp.path())?;
    let find = || {
        client
            .projects()?
            .into_iter()
            .find(|row| {
                row.device_id == uuid(t.device)
                    && row.workspace_id == uuid(t.workspace)
                    && row.project_id == uuid(t.project)
                    && !row.access_pending
                    && row.business_access
            })
            .ok_or("restricted")
    };
    let row = find()?;
    let input=serde_json::to_vec(&serde_json::json!({"ticket_id":uuid(t.ticket),"mode":"preview",
        "purpose":"recovery","format":"json","audience":"self","memory":"off","include_shared":false,
        "budget_units":budget})).map_err(|_|"invalid")?;
    let out = client.run(&row.args("compile-context"), &input, 45)?;
    match out.code {
        0 | 7 if out.diagnostics == 0 && out.stdout.len() <= 2 << 20 => {
            if !find()?.same(&row) {
                return Err("changed");
            }
            Ok(out.stdout)
        }
        3 => Err("restricted"),
        4 => Err("changed"),
        5 => Err("budget"),
        6 => Err("offline"),
        _ => Err("unsupported"),
    }
}

// An empty route array alone never proves that the workspace has no projects.
#[derive(Deserialize)]
pub(crate) struct Issue {
    origin:String,
    device_id:Option<String>,
    workspace_id:Option<String>,
    reason:String,
}
pub(crate) struct Catalog {
    pub routes:Vec<Project>,
    pub failures:Vec<Issue>,
}

pub(crate) fn catalog(thread:&str)->Result<Catalog>{
    let dir=tempfile::tempdir().map_err(|_|"directory")?;
    Client::local(thread, dir.path())?.catalog()
}

pub(crate) fn missing_reason(issues:&[Issue], pin:Option<(&str,&str,&str)>)->&'static str {
    if issues.is_empty() && pin.is_none(){return "unconfigured"}
    let mut matching=Vec::new();
    let mut unknown=false;
    for issue in issues{
        if let Some((origin,device,workspace))=pin{
            if issue.origin!=origin || issue.workspace_id.as_deref().is_some_and(|id|!workspace.is_empty() && id!=workspace){continue}
            if issue.device_id.is_none(){
                unknown|=matches!(issue.reason.as_str(),"timeout"|"probe_failed");
                continue
            }
            if issue.device_id.as_deref()!=Some(device){continue}
        }
        matching.push(issue.reason.as_str());
    }
    if matching.is_empty(){return if unknown {"offline"}else{"unavailable"}}
    if matching.iter().any(|r|matches!(*r,"timeout"|"probe_failed")){"offline"}
    else if matching.iter().all(|r|*r=="credential_inactive"){"inactive"}
    else if matching.iter().any(|r|matches!(*r,"access_denied"|"unauthorized")){"restricted"}
    else{"unavailable"}
}

fn parse_routes(value: Value) -> Result<Vec<Project>> {
    let rows: Vec<Project> = serde_json::from_value(value).map_err(|_| "invalid")?;
    let mut seen = std::collections::BTreeSet::new();
    for row in &rows {
        if !valid(&row.project_id)
            || !valid(&row.workspace_id)
            || !valid(&row.device_id)
            || !trusted_origin(&row.origin)
            || !seen.insert((&row.device_id, &row.project_id))
        {
            return Err("invalid");
        }
    }
    Ok(rows)
}

pub fn list(thread: &str) -> Result<Vec<Project>> {
    let dir = tempfile::tempdir().map_err(|_| "directory")?;
    Client::local(thread, dir.path())?.projects()
}

impl Project {
    pub fn same(&self, other: &Self) -> bool {
        self.device_id == other.device_id
            && self.project_id == other.project_id
            && self.workspace_id == other.workspace_id
            && self.origin == other.origin
            && self.use_device_flag == other.use_device_flag
    }

    fn args<'a>(&'a self, command: &'a str) -> Vec<&'a str> {
        let mut args = vec![];
        if self.use_device_flag {
            args.extend(["--device", self.device_id.as_str()]);
        }
        args.extend(["--project", self.project_id.as_str(), command]);
        args
    }

    fn check(&self, thread: &str, status: &Value, caps: &Value) -> Result<()> {
        let target = super::bridge::workspace::Target::from(self);
        if !target.status_matches(thread, status)
            || !target.caps_match(caps, &status["session_id"])
            || status["authorization"] != "authorized"
            || !self.business_access
            || status["context"]["business_access"] != true
            || status["context"]["access_pending"] != self.access_pending
        {
            return Err("changed");
        }
        if caps["status"] == "unsupported"
            || caps["context"]["protocol_version"] != 1
            || status["context"]["capabilities_version"] != 1
        {
            return Err("unsupported");
        }
        match caps["context"]["operations"]["board.overview"]["status"].as_str() {
            Some("available") => Ok(()),
            Some("denied") => Err("restricted"),
            _ => Err("unavailable"),
        }
    }

    pub fn business_summary(&self) -> Result<Value> {
        let thread = thread()?;
        let tmp = tempfile::tempdir().map_err(|_| "directory")?;
        let client = Client::local(&thread, tmp.path())?;
        self.summary_with(&thread, |op| {
            let mut args = self.args(op);
            if op == "business" {
                args.push("assistant.project-summary");
                return parse_reply(client.run(&args, b"{}", 45)?);
            }
            client.invoke(&args)
        })
    }

    fn summary_with(&self, thread: &str, mut read: impl FnMut(&str) -> Result<Value>) -> Result<Value> {
        if !self.business_access || self.access_pending { return Err("restricted"); }
        let status = read("status")?;
        let caps = read("capabilities")?;
        self.check(thread, &status, &caps)?;
        let op = &caps["context"]["operations"]["assistant.project-summary"];
        match op["status"].as_str() {
            Some("available" | "conditional") => (),
            Some("denied") => return Err("restricted"),
            _ => return Err("unsupported"),
        }
        let reply = read("business")?;
        if reply["device_id"] != self.device_id || reply["session_id"] != status["session_id"]
            || reply["context"]["project_id"] != self.project_id {
            return Err("changed");
        }
        Ok(reply["context"].clone())
    }

    fn name_for(&self, view: &Value) -> Result<String> {
        if view["device_id"] != self.device_id || view["context"]["ID"] != self.project_id {
            return Err("changed");
        }
        Ok(clean(&view["context"]["Name"])?.to_owned())
    }

    /// Resolve a label for display only. Selection still requires verify().
    pub fn label(&self, thread: &str) -> Result<String> {
        let tmp = tempfile::tempdir().map_err(|_| "directory")?;
        let client = Client::local(thread, tmp.path())?;
        self.name_for(&client.invoke(&self.args("overview"))?)
    }

    pub fn verify(&self, thread: &str, sync: bool) -> Result<String> {
        self.verified(thread, sync).map(|(name, _)| name)
    }

    pub(super) fn verified(&self, thread: &str, sync: bool) -> Result<(String, Value)> {
        let tmp = tempfile::tempdir().map_err(|_| "directory")?;
        let client = Client::local(thread, tmp.path())?;
        self.inspect(thread, sync, |op| client.invoke(&self.args(op)))
    }
    fn inspect(
        &self,
        thread: &str,
        sync: bool,
        mut read: impl FnMut(&str) -> Result<Value>,
    ) -> Result<(String, Value)> {
        let caps = read("capabilities")?;
        let status = read("status")?;
        self.check(thread, &status, &caps)?;
        let view = read("overview")?;
        if view["session_id"] != status["session_id"] {
            return Err("changed");
        }
        let name = self.name_for(&view)?;
        if sync {
            if !super::bridge::workspace::Probe::can_sync(&status) {
                return Err("changed");
            }
            if read("sync-access")?["device_id"] != self.device_id {
                return Err("changed");
            }
        }
        Ok((name, status))
    }

    fn apply_args<'a>(&'a self, old: Option<&'a Binding>, unlink: bool) -> Result<Vec<&'a str>> {
        let mut args = self.args("init");
        args.extend(["--non-interactive", "--project-id", &self.project_id]);
        match old {
            Some(b) if b.origin != self.origin => return Err("changed"),
            Some(b) if unlink && b.project_id == self.project_id => args.push("--unlink"),
            _ if unlink => return Err("changed"),
            Some(b) if b.project_id != self.project_id => {
                args.extend(["--relink", "--expected-project-id", &b.project_id])
            }
            Some(_) => return Err("bound"),
            None => {}
        }
        Ok(args)
    }

    pub fn apply(
        &self,
        thread: &str,
        cwd: &Path,
        old: Option<&Binding>,
        unlink: bool,
    ) -> Result<Option<Binding>> {
        let client = Client::local(thread, cwd)?;
        self.apply_checked(old, unlink, || client.binding(), |args| client.invoke(args))
    }

    fn apply_checked(
        &self,
        old: Option<&Binding>,
        unlink: bool,
        mut read: impl FnMut() -> Result<Option<Binding>>,
        write: impl FnOnce(&[&str]) -> Result<Value>,
    ) -> Result<Option<Binding>> {
        if read()?.as_ref() != old {
            return Err("changed");
        }
        let reply = write(&self.apply_args(old, unlink)?)?;
        let current = read().map_err(|_| "unconfirmed")?;
        if unlink {
            if reply["status"] != "unlinked" || current.is_some() {
                return Err("unconfirmed");
            }
        } else if reply["status"] != "ready"
            || reply["project_id"] != self.project_id
            || reply["hub_url"] != self.origin
            || !current
                .as_ref()
                .is_some_and(|b| b.project_id == self.project_id && b.origin == self.origin)
        {
            return Err("unconfirmed");
        }
        Ok(current)
    }
}

pub fn binding(thread: &str, cwd: &Path) -> Result<Option<Binding>> {
    Client::local(thread, cwd)?.binding()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const PROJECT: &str = "11111111-1111-4111-8111-111111111111";
    const WORK: &str = "22222222-2222-4222-8222-222222222222";
    const DEVICE: &str = "33333333-3333-4333-8333-333333333333";
    const SESSION: &str = "44444444-4444-4444-8444-444444444444";
    #[test]
    #[ignore = "requires a pinned Client and an HTTPS test Hub"]
    fn native_pairing_preflight() {
        let home = profile().unwrap();
        let image = std::path::PathBuf::from(std::env::var_os("PAIR_TEST_CLIENT").unwrap());
        let origin = std::env::var("PAIR_TEST_ORIGIN").unwrap();
        let result = pair_with(
            &home,
            &image,
            &origin,
            |challenge| {
                assert_eq!(challenge.len(), 64);
                assert!(challenge.bytes().all(|c| c.is_ascii_hexdigit()));
                Err("stop_before_browser")
            },
            || true,
        );
        assert_eq!(result, Err("stop_before_browser"));
    }
    fn row() -> Value {
        json!({"project_id":PROJECT,"workspace_id":WORK,"device_id":DEVICE,"origin":"https://hub.example","business_access":true,"access_pending":true,"use_device_flag":true,"name":"unverified"})
    }
    fn project() -> Project {
        parse_routes(json!([row()])).unwrap().pop().unwrap()
    }
    fn reply(op: &str) -> Value {
        let mut r = json!({"device_id":DEVICE,"session_id":SESSION,"authorization":"authorized","agent":"codex","native_id":"chat","context":{"workspace_id":WORK,"project_id":PROJECT,"capabilities_version":1,"business_access":true,"access_pending":true}});
        match op {
            "status" => r["context"]["expires_at"] = "9999-12-31T00:00:00Z".into(),
            "capabilities" => {
                let c = &mut r["context"];
                c["actor_id"] = SESSION.into();
                c["protocol_version"] = 1.into();
                c["operations"] = json!({"board.overview":{"status":"available"}});
            }
            "overview" => r["context"] = json!({"ID":PROJECT,"Name":"Example"}),
            "sync-access" => return json!({"device_id":DEVICE}),
            _ => panic!("unexpected command {op}"),
        }
        r
    }
    #[test]
    fn business_summary_is_bound_to_registration_session_and_project() {
        let mut p = project();
        p.access_pending = false;
        let response = |op: &str| {
            if op == "business" {
                return json!({"device_id":DEVICE,"session_id":SESSION,"context":{"project_id":PROJECT,"name":"Home"}});
            }
            let mut r = reply(op);
            r["context"]["access_pending"] = false.into();
            r["context"]["operations"]["assistant.project-summary"]["status"] = "conditional".into();
            r
        };
        assert_eq!(p.summary_with("chat", |op| Ok(response(op))).unwrap()["name"], "Home");
        for (command, path) in [("status","/context/business_access"), ("status","/authorization"),
            ("capabilities","/context/operations/assistant.project-summary/status"),
            ("business","/session_id"),("business","/device_id"),("business","/context/project_id")] {
            assert!(p.summary_with("chat", |op| {
                let mut r = response(op);
                if op == command { *r.pointer_mut(path).unwrap() = "denied".into(); }
                Ok(r)
            }).is_err());
        }
        p.business_access = false;
        assert!(p.summary_with("chat", |_| panic!()).is_err());
    }

    #[test]
    fn rejects_ambiguous_routes_and_untrusted_origins() {
        assert!(project().name.is_none());
        assert!(parse_routes(json!([row(), row()])).is_err());
        for (key, value) in [
            ("workspace_id", ""),
            ("origin", "http://hub.example"),
            ("origin", "https://hub.example/p"),
            ("origin", "https://other@hub.example"),
            ("project_id", "name"),
        ] {
            let mut p = row();
            p[key] = value.into();
            assert_eq!(parse_routes(json!([p])), Err("invalid"));
        }
    }
    #[test]
    fn only_a_matching_registration_can_report_inactive(){
        let pin=Some(("https://h.test","a","w"));
        let issue=|id:&str,reason:&str| Issue{origin:"https://h.test".into(),device_id:Some(id.into()),workspace_id:Some("w".into()),reason:reason.into()};
        assert_eq!(missing_reason(&[],None),"unconfigured");
        assert_eq!(missing_reason(&[issue("b","timeout"),issue("a","credential_inactive")],pin),"inactive");
        assert_eq!(missing_reason(&[issue("a","timeout"),issue("b","credential_inactive")],pin),"offline");
        assert_eq!(missing_reason(&[issue("b","credential_inactive")],pin),"unavailable");
        assert_eq!(missing_reason(&[issue("a","unauthorized")],pin),"restricted");
    }
    #[test]
    fn retry_on_original_route_without_creation_or_binding() {
        let p = project();
        let mut calls = vec![];
        for (sync, fail) in [(false, false), (true, true), (true, false)] {
            calls.clear();
            let result = p.inspect("chat", sync, |op| {
                calls.push(op.to_owned());
                if op == "sync-access" && fail {
                    return Err("offline");
                }
                Ok(reply(op))
            });
            assert_eq!(
                result.map(|(name, _)| name),
                if fail {
                    Err("offline")
                } else {
                    Ok("Example".into())
                }
            );
            assert_eq!(&calls[..3], ["capabilities", "status", "overview"]);
            assert_eq!(&calls[3..], if sync { &["sync-access"][..] } else { &[] });
        }
        assert_eq!(
            p.args("sync-access"),
            ["--device", DEVICE, "--project", PROJECT, "sync-access"]
        );
    }
    #[test]
    fn mismatch_or_denial_stops_before_sync() {
        for (op, path) in [
            ("status", "/native_id"),
            ("status", "/context/access_pending"),
            ("status", "/context/workspace_id"),
            ("status", "/context/capabilities_version"),
            ("capabilities", "/device_id"),
            ("capabilities", "/context/operations/board.overview/status"),
            ("overview", "/session_id"),
            ("overview", "/context/ID"),
            ("overview", "/context/Name"),
        ] {
            assert!(
                project()
                    .inspect("chat", true, |actual| {
                        assert_ne!(actual, "sync-access");
                        let mut v = reply(actual);
                        if op == actual {
                            *v.pointer_mut(path).unwrap() = Value::Null;
                        }
                        Ok(v)
                    })
                    .is_err()
            );
        }
    }
    #[test]
    fn sync_needs_a_current_workspace_grant_even_after_selection() {
        for end in [json!("2000-01-01T00:00:00Z"), json!("bad"), Value::Null] {
            let result = project().inspect("chat", true, |op| {
                assert_ne!(op, "sync-access");
                let mut v = reply(op);
                if op == "status" {
                    v["context"]["expires_at"] = end.clone();
                }
                Ok(v)
            });
            assert_eq!(result, Err("changed"));
        }
    }
    #[test]
    fn unverified_project_cannot_be_selected_or_synced() {
        let mut p = project();
        p.business_access = false;
        let read = |op: &str| {
            assert_ne!(op, "sync-access");
            let mut r = reply(op);
            if op == "status" {
                r["context"]["business_access"] = false.into();
            }
            Ok(r)
        };
        assert_eq!(p.inspect("chat", false, read), Err("changed"));
        assert_eq!(p.inspect("chat", true, read), Err("changed"));
    }
    #[test]
    fn binding_checks_both_sides_of_the_only_write() {
        let p = project();
        let bound = Binding {
            origin: p.origin.clone(),
            project_id: PROJECT.into(),
        };
        assert_eq!(
            p.apply_checked(
                None,
                false,
                || Ok(Some(bound.clone())),
                |_| panic!("stale binding")
            ),
            Err("changed")
        );
        for last in [Err("offline"), Ok(None), Ok(Some(bound.clone()))] {
            let expected = if last == Ok(Some(bound.clone())) {
                last.clone()
            } else {
                Err("unconfirmed")
            };
            let mut reads = [Ok(None), last].into_iter();
            let result = p.apply_checked(
                None,
                false,
                || reads.next().unwrap(),
                |args| {
                    assert_eq!(args, p.apply_args(None, false)?);
                    Ok(json!({"status":"ready","project_id":PROJECT,"hub_url":p.origin}))
                },
            );
            assert_eq!(result, expected);
            assert_eq!(reads.len(), 0);
        }
    }
    #[test]
    fn confirmed_local_changes_require_exact_old_binding() {
        let p = project();
        let mut old = Binding {
            origin: p.origin.clone(),
            project_id: WORK.into(),
        };
        let mut expected = p.args("init");
        expected.extend(["--non-interactive", "--project-id", PROJECT]);
        assert_eq!(p.apply_args(None, false).unwrap(), expected);
        assert_eq!(p.apply_args(None, true), Err("changed"));
        assert_eq!(p.apply_args(Some(&old), true), Err("changed"));
        assert_eq!(
            &p.apply_args(Some(&old), false).unwrap()[expected.len()..],
            ["--relink", "--expected-project-id", WORK]
        );
        old.project_id = PROJECT.into();
        assert_eq!(p.apply_args(Some(&old), false), Err("bound"));
        expected.push("--unlink");
        assert_eq!(p.apply_args(Some(&old), true).unwrap(), expected);
        old.origin = "https://another.example".into();
        assert_eq!(p.apply_args(Some(&old), true), Err("changed"));
        assert_eq!(p.apply_args(Some(&old), false), Err("changed"));
    }
}
