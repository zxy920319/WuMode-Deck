//! Read-only Codex diagnostics. Never authorizes execution or replaces the
//! original task-bound bridge. No profile discovery, sync or pairing on read.
use super::{profile, valid};
use crate::tools::onboarding::{self, Client, Project};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Target {
    workspace_id: String,
    device_id: String,
    project_id: String,
    agent: String,
    use_device_flag: bool,
    operation: String,
    ticket_id: Option<String>,
}

impl From<&Project> for Target {
    fn from(p: &Project) -> Self {
        Self {
            workspace_id: p.workspace_id.clone(),
            device_id: p.device_id.clone(),
            project_id: p.project_id.clone(),
            use_device_flag: p.use_device_flag,
            agent: "codex".into(),
            operation: "board.overview".into(),
            ticket_id: None,
        }
    }
}

impl Target {
    pub fn valid(&self) -> bool {
        valid(&self.workspace_id)
            && valid(&self.device_id)
            && valid(&self.project_id)
            && self.agent == "codex"
            && self.ticket_id.as_deref().is_none_or(valid)
            && !self.operation.is_empty()
            && self.operation.len() <= 128
            && self
                .operation
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
    }

    fn matches(&self, reply: &Value) -> bool {
        reply["device_id"] == self.device_id
            && reply["context"]["project_id"] == self.project_id
            && reply["context"]["workspace_id"] == self.workspace_id
    }

    pub(in crate::tools) fn status_matches(&self, thread: &str, status: &Value) -> bool {
        self.matches(status)
            && status["agent"] == self.agent
            && status["native_id"] == thread
            && status["session_id"].as_str().is_some_and(valid)
    }

    pub(in crate::tools) fn caps_match(&self, caps: &Value, session: &Value) -> bool {
        self.matches(caps)
            && caps["session_id"] == *session
            && caps["context"]["actor_id"].as_str().is_some_and(valid)
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Access {
    Workspace,
    Legacy,
    Expired,
    Revoked,
    Unknown,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Connection {
    Online,
    Offline,
    ClientUnavailable,
    CredentialInactive,
    Denied,
    Mismatch,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Action {
    Available,
    Conditional,
    Denied,
    Unsupported,
    OwnerRequired,
    Occupied,
    Continuable,
    Unknown,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Snapshot {
    access: Access,
    access_pending: Option<bool>,
    action: Action,
    checked_at: i64,
    expires_at: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    generation: u64,
    connection: Connection,
    // This is historical information only when the connection is not online.
    last_verified: Option<Snapshot>,
}

impl Report {
    pub fn ready_workspace(&self) -> bool {
        self.connection == Connection::Online
            && self.last_verified.is_some_and(|s| {
                s.access == Access::Workspace
                    && s.access_pending == Some(false)
                    && s.action == Action::Available
            })
    }
}

#[derive(Default)]
pub struct Monitor {
    generation: u64,
    target: Option<Target>,
    thread: String,
    last: Option<Snapshot>,
}

pub struct Probe {
    target: Target,
    generation: u64,
    thread: String,
}

impl Monitor {
    pub fn invalidate(&mut self) {
        self.generation += 1;
        self.target = None;
        self.last = None;
        self.thread.clear();
    }

    pub fn begin(&mut self, target: Target) -> Option<Probe> {
        if !target.valid() {
            self.invalidate();
            return None;
        }
        if self.target.as_ref() != Some(&target) {
            self.last = None;
            // Keep the Desktop session stable when only the operation changes.
            // Never borrow a running Agent's identity or cache across targets.
            if self.target.as_ref().is_none_or(|old| {
                old.workspace_id != target.workspace_id
                    || old.device_id != target.device_id
                    || old.agent != target.agent
                    || old.project_id != target.project_id
                    || old.use_device_flag != target.use_device_flag
            }) {
                self.invalidate();
                self.thread = crate::model_settings::assistant::id().ok()?;
            }
            self.target = Some(target.clone());
        }
        self.generation += 1;
        Some(Probe {
            target,
            generation: self.generation,
            thread: self.thread.clone(),
        })
    }

    pub fn finish(&mut self, result: Report) -> Option<Report> {
        if result.generation != self.generation {
            return None;
        }
        if result.connection == Connection::Online {
            self.last = result.last_verified;
        } else if result.connection != Connection::Offline {
            self.last = None;
        }
        Some(Report {
            last_verified: self.last,
            ..result
        })
    }
}

type Check<T> = std::result::Result<T, Connection>;
impl Probe {
    pub(crate) fn can_sync(status: &Value) -> bool {
        Self::snapshot(status, Action::Available)
            .is_ok_and(|s| s.access == Access::Workspace && s.access_pending == Some(true))
    }

    // Both the label and the display state come from this same live route.
    // verified() checks the actor, session, scope and board.overview first.
    pub fn select(&self, project: &mut Project) -> onboarding::Result<Report> {
        if self.target != Target::from(&*project) {
            return Err("changed");
        }
        let (name, status) = project.verified(&self.thread, false)?;
        project.name = Some(name);
        Ok(self.report(Self::snapshot(&status, Action::Available)))
    }

    pub fn run(&self) -> Report {
        self.report(self.live())
    }

    fn report(&self, result: Check<Snapshot>) -> Report {
        Report {
            generation: self.generation,
            connection: result.as_ref().err().copied().unwrap_or(Connection::Online),
            last_verified: result.ok(),
        }
    }

    fn live(&self) -> Check<Snapshot> {
        let home = profile().map_err(|_| Connection::ClientUnavailable)?;
        self.live_at(&home)
    }

    fn live_at(&self, home: &std::path::Path) -> Check<Snapshot> {
        let cwd = tempfile::tempdir().map_err(|_| Connection::Unavailable)?;
        let client = Client::new(home, &self.thread, cwd.path()).map_err(|error| match error {
            "client" => Connection::ClientUnavailable,
            _ => Connection::Unavailable,
        })?;
        self.inspect(|op, input| {
            let mut args = Vec::new();
            if self.target.use_device_flag {
                args.extend(["--device", self.target.device_id.as_str()]);
            }
            args.extend(["--project", self.target.project_id.as_str(), op]);
            let out = client
                .run(&args, input, 30)
                .map_err(|_| Connection::Unavailable)?;
            decode(out.code, out.diagnostics, &out.stdout)
        })
    }

    fn snapshot(status: &Value, action: Action) -> Check<Snapshot> {
        let c = &status["context"];
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let expires_at = match c["expires_at"].as_str() {
            Some("9999-12-31T00:00:00Z") => None,
            Some(raw) => Some(
                time::OffsetDateTime::parse(raw, &time::format_description::well_known::Rfc3339)
                    .map_err(|_| Connection::Unavailable)?
                    .unix_timestamp(),
            ),
            None => return Err(Connection::Unavailable),
        };
        // Current Client reports inactive without distinguishing revocation
        // from expiry. Only an explicit, identity-checked verdict can do so.
        let access = match status["authorization"].as_str() {
            Some("revoked") => Access::Revoked,
            Some("expired") => Access::Expired,
            Some("authorized") if expires_at.is_some_and(|end| end <= now) => Access::Expired,
            Some("authorized") => match c["business_access"].as_bool() {
                Some(true) => Access::Workspace,
                Some(false) => Access::Legacy,
                None => Access::Unknown,
            },
            _ => Access::Unknown,
        };
        let active = matches!(access, Access::Workspace | Access::Legacy);
        Ok(Snapshot {
            access,
            checked_at: now,
            expires_at,
            access_pending: if active {
                c["access_pending"].as_bool()
            } else {
                None
            },
            action: if active { action } else { Action::Unknown },
        })
    }

    fn inspect(&self, run: impl Fn(&str, &[u8]) -> Check<Value>) -> Check<Snapshot> {
        // Capabilities provides typed errors even when a failed status emits
        // only diagnostics. Never interpret human-readable stderr as revocation.
        let caps = run("capabilities", b"{}")?;
        let status = run("status", b"{}")?;
        let c = &status["context"];
        if !self.target.status_matches(&self.thread, &status) {
            return Err(Connection::Mismatch);
        }
        let session = &status["session_id"];
        let mut state = Self::snapshot(&status, Action::Unknown)?;
        if !matches!(state.access, Access::Workspace | Access::Legacy) {
            return Ok(state);
        }
        if caps["status"] == "unsupported" {
            state.action = Action::Unsupported;
            return Ok(state);
        }
        if !self.target.caps_match(&caps, session) {
            return Err(Connection::Mismatch);
        }
        if caps["context"]["protocol_version"] != 1 || c["capabilities_version"] != 1 {
            state.action = Action::Unsupported;
            return Ok(state);
        }
        state.action =
            match caps["context"]["operations"][&self.target.operation]["status"].as_str() {
                Some("available") => Action::Available,
                Some("conditional") => Action::Conditional,
                Some("owner_required") => Action::OwnerRequired,
                Some("denied") => Action::Denied,
                Some("unsupported") => Action::Unsupported,
                _ => Action::Unknown,
            };
        if let Some(id) = &self.target.ticket_id
            && matches!(
                self.target.operation.as_str(),
                "board.claim" | "board.start"
            )
            && matches!(state.action, Action::Conditional | Action::Available)
        {
            let ticket = run("context", json!({"ticket_id":id}).to_string().as_bytes())?;
            if ticket["device_id"] != self.target.device_id
                || ticket["session_id"] != *session
                || ticket["ticket_id"] != *id
                || ticket["context"]["ticket"]["id"] != *id
                || ticket["context"]["ticket"]["project_id"] != self.target.project_id
            {
                return Err(Connection::Mismatch);
            }
            if matches!(ticket["state"].as_str(), Some("in_progress" | "blocked"))
                && ticket["assigned_to_caller"] != true
            {
                state.action = if ticket["continuable_execution_id"]
                    .as_str()
                    .is_some_and(valid)
                {
                    Action::Continuable
                } else {
                    Action::Occupied
                };
            }
        }
        Ok(state)
    }
}

fn decode(code: u32, diagnostics: usize, bytes: &[u8]) -> Check<Value> {
    crate::unique::check(bytes).map_err(|_| Connection::Unavailable)?;
    let value: Value = serde_json::from_slice(bytes).map_err(|_| Connection::Unavailable)?;
    if code == 0 && diagnostics == 0 {
        return Ok(value);
    }
    match value["status"].as_str() {
        Some("credential_inactive") => Err(Connection::CredentialInactive),
        Some("unauthorized") => Err(Connection::Denied),
        Some("target_mismatch") => Err(Connection::Mismatch),
        Some("offline") => Err(Connection::Offline),
        Some("unsupported") => Ok(value),
        _ => Err(Connection::Unavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: &str = "11111111-1111-4111-8111-111111111111";
    const D: &str = "22222222-2222-4222-8222-222222222222";
    const P: &str = "33333333-3333-4333-8333-333333333333";
    const S: &str = "44444444-4444-4444-8444-444444444444";
    const T: &str = "55555555-5555-4555-8555-555555555555";

    fn target() -> Target {
        Target {
            workspace_id: W.into(),
            device_id: D.into(),
            project_id: P.into(),
            agent: "codex".into(),
            use_device_flag: true,
            operation: "board.start".into(),
            ticket_id: None,
        }
    }
    fn check(probe: &Probe, change: impl Fn(&str, &mut Value)) -> Check<Snapshot> {
        probe.inspect(|op, bytes| {
            let mut v =
                json!({"device_id":D,"session_id":S,"context":{"workspace_id":W,"project_id":P}});
            match op {
                "status" => {
                    v["agent"] = "codex".into();
                    v["native_id"] = probe.thread.clone().into();
                    v["authorization"] = "authorized".into();
                    v["context"]["expires_at"] = "9999-12-31T00:00:00Z".into();
                    v["context"]["access_pending"] = false.into();
                    v["context"]["capabilities_version"] = 1.into();
                    v["context"]["business_access"] = true.into();
                }
                "capabilities" => {
                    v["context"]["actor_id"] = S.into();
                    v["context"]["protocol_version"] = 1.into();
                    v["context"]["operations"] = json!({"board.start":{"status":"conditional"}});
                }
                "context" => {
                    assert_eq!(
                        serde_json::from_slice::<Value>(bytes).unwrap(),
                        json!({"ticket_id":T})
                    );
                    v["state"] = "in_progress".into();
                    v["ticket_id"] = T.into();
                    v["context"]["ticket"] = json!({"id":T,"project_id":P});
                }
                _ => panic!("unexpected command {op}"),
            }
            change(op, &mut v);
            Ok(v)
        })
    }

    #[test]
    fn project_selection_cannot_reuse_another_route_or_revive_an_expired_status() {
        let mut project = Project {
            workspace_id: W.into(),
            device_id: D.into(),
            project_id: P.into(),
            origin: "https://example.invalid".into(),
            use_device_flag: true,
            business_access: false,
            access_pending: false,
            name: None,
        };
        let mut monitor = Monitor::default();
        let probe = monitor.begin(Target::from(&project)).unwrap();
        project.use_device_flag = false;
        assert_eq!(probe.select(&mut project).unwrap_err(), "changed");
        let mut status = json!({"authorization":"authorized","context":{"business_access":false}});
        assert_eq!(
            Probe::snapshot(&status, Action::Available).unwrap_err(),
            Connection::Unavailable
        );
        status["context"]["expires_at"] = "2001-01-01T00:00:00Z".into();
        let snapshot = Probe::snapshot(&status, Action::Available).unwrap();
        assert_eq!(snapshot.access, Access::Expired);
        assert_eq!(snapshot.action, Action::Unknown);
        monitor.invalidate();
        assert!(monitor.finish(probe.report(Ok(snapshot))).is_none());
    }

    #[test]
    fn legacy_and_missing_fields_never_infer_workspace_access() {
        let p = Monitor::default().begin(target()).unwrap();
        for (raw, expected) in [
            (Value::Null, Access::Unknown),
            (json!(false), Access::Legacy),
        ] {
            let state = check(&p, |op, v| {
                if op == "status" {
                    v["context"]["unified_device"] = true.into();
                    v["context"]["project_scopes"] =
                        json!({"read":true,"execution:report":true,"execution:start":true});
                    v["context"]["business_access"] = raw.clone();
                }
            })
            .unwrap();
            assert_eq!(state.access, expected);
        }
        let missing = check(&p, |op, v| {
            if op == "capabilities" {
                v["context"]["operations"] = Value::Null
            }
        })
        .unwrap();
        assert_eq!(missing.action, Action::Unknown);
        assert_eq!(missing.access, Access::Workspace);
        let old = check(&p, |op, v| {
            if op == "capabilities" {
                *v = json!({"status":"unsupported"})
            }
        })
        .unwrap();
        assert_eq!(old.action, Action::Unsupported);
        assert_eq!(old.access, Access::Workspace);
        let isolated = tempfile::tempdir().unwrap();
        let no_cli = p.report(p.live_at(isolated.path()));
        assert_eq!(no_cli.connection, Connection::ClientUnavailable);
        assert!(no_cli.last_verified.is_none());
    }

    #[test]
    fn pending_owner_and_occupied_are_separate_from_access() {
        let mut t = target();
        t.ticket_id = Some(T.into());
        let p = Monitor::default().begin(t).unwrap();
        let occupied = check(&p, |op, v| {
            if op == "status" {
                v["context"]["access_pending"] = true.into()
            }
        })
        .unwrap();
        assert_eq!(occupied.access, Access::Workspace);
        assert_eq!(occupied.access_pending, Some(true));
        assert_eq!(occupied.action, Action::Occupied);
        let continuation = check(&p, |op, v| {
            if op == "context" {
                v["continuable_execution_id"] = T.into()
            }
        })
        .unwrap();
        assert_eq!(continuation.action, Action::Continuable);
        let owner = check(&p, |op, v| {
            assert_ne!(op, "context");
            if op == "capabilities" {
                v["context"]["operations"]["board.start"]["status"] = "owner_required".into()
            }
        })
        .unwrap();
        assert_eq!(owner.access, Access::Workspace);
        assert_eq!(owner.action, Action::OwnerRequired);
    }

    #[test]
    fn cross_identity_replies_are_discarded() {
        let p = Monitor::default().begin(target()).unwrap();
        for (command, key) in [
            ("status", "agent"),
            ("status", "native_id"),
            ("status", "device_id"),
            ("capabilities", "session_id"),
            ("capabilities", "device_id"),
        ] {
            assert_eq!(
                check(&p, |op, v| if op == command {
                    v[key] = W.into()
                })
                .unwrap_err(),
                Connection::Mismatch
            );
        }
        for key in ["workspace_id", "project_id"] {
            for cmd in ["status", "capabilities"] {
                assert_eq!(
                    check(&p, |op, v| if op == cmd {
                        v["context"][key] = T.into()
                    })
                    .unwrap_err(),
                    Connection::Mismatch
                );
            }
        }
    }

    #[test]
    fn offline_is_historical_and_stale_updates_cannot_revive_access() {
        let mut m = Monitor::default();
        let p = m.begin(target()).unwrap();
        let last = m
            .finish(p.report(check(&p, |_, _| {})))
            .unwrap()
            .last_verified
            .unwrap();
        let offline = m.begin(target()).unwrap();
        let err = decode(1, 1, br#"{"status":"offline"}"#).unwrap_err();
        let historical = m.finish(offline.report(Err(err))).unwrap();
        assert_eq!(historical.connection, Connection::Offline);
        assert_eq!(
            historical.last_verified.unwrap().checked_at,
            last.checked_at
        );
        let stale = m.begin(target()).unwrap();
        let latest = m.begin(target()).unwrap();
        let inactive = decode(1, 1, br#"{"status":"credential_inactive"}"#).unwrap_err();
        let rejected = m.finish(latest.report(Err(inactive))).unwrap();
        assert_eq!(rejected.connection, Connection::CredentialInactive);
        assert!(rejected.last_verified.is_none());
        assert!(m.finish(stale.report(check(&stale, |_, _| {}))).is_none());
        let old = m.begin(target()).unwrap();
        let mut next = target();
        next.device_id = T.into();
        let new = m.begin(next).unwrap();
        assert_ne!(old.thread, new.thread);
        assert!(m.finish(old.report(check(&old, |_, _| {}))).is_none());
        assert!(
            m.finish(new.report(Err(Connection::Offline)))
                .unwrap()
                .last_verified
                .is_none()
        );
        m.invalidate();
        assert!(m.finish(new.report(check(&new, |_, _| {}))).is_none());
    }

    #[test]
    fn require_specific_evidence_for_expired_or_revoked() {
        let p = Monitor::default().begin(target()).unwrap();
        for (auth, expect) in [("expired", Access::Expired), ("revoked", Access::Revoked)] {
            let verified = check(&p, |op, v| {
                if op == "status" {
                    v["authorization"] = auth.into()
                }
            })
            .unwrap();
            assert_eq!(verified.access, expect);
            assert_eq!(verified.action, Action::Unknown);
        }
        let old = check(&p, |op, v| {
            if op == "status" {
                v["context"]["expires_at"] = "2000-01-01T00:00:00Z".into()
            }
        })
        .unwrap();
        assert_eq!(old.access, Access::Expired);
        assert_eq!(
            decode(
                1,
                1,
                br#"{"status":"offline","status":"credential_inactive"}"#
            )
            .unwrap_err(),
            Connection::Unavailable
        );
    }

    #[test]
    fn headless_recovery_returns_only_display_fields() {
        let mut service = crate::service::Service::default();
        let mut monitor = Monitor::default();
        let epoch = service.call(br#"{"action":"start"}"#, false).epoch;
        let frame = json!({"epoch":epoch, "action":"workspace_access",
            "target":{"agent":"codex","project_id":P,"workspace_id":W,"device_id":D,
                      "use_device_flag":true,"operation":"board.start"}})
        .to_string();
        for outcome in ["online", "offline", "credential_inactive", "online"] {
            let selected = service.access_query(frame.as_bytes()).unwrap();
            let p = monitor.begin(selected).unwrap();
            let state = match outcome {
                "offline" => Err(Connection::Offline),
                "credential_inactive" => Err(Connection::CredentialInactive),
                _ => check(&p, |_, v| v["secret"] = json!("do-not-serialize")),
            };
            let response = serde_json::to_value(monitor.finish(p.report(state)).unwrap()).unwrap();
            assert_eq!(response["connection"], outcome);
            assert_eq!(
                response["last_verified"].is_null(),
                outcome == "credential_inactive"
            );
            let raw = response.to_string();
            for identity in [S, W, P, D, &p.thread, "do-not-serialize"] {
                assert!(!raw.contains(identity));
            }
        }
    }

    #[test]
    fn service_limits_queries_to_validated_targets_and_active_epochs() {
        let mut service = crate::service::Service::default();
        let epoch = service.call(br#"{"action":"start"}"#, false).epoch;
        let mut q = json!({"epoch":epoch,"action":"workspace_access","target":{"agent":"codex","project_id":P,"workspace_id":W,"device_id":D,"use_device_flag":true,"operation":"board.start"}});
        assert!(service.access_query(q.to_string().as_bytes()).is_some());
        for key in ["agent", "project_id", "operation", "path", "command"] {
            q["target"][key] = "--unexpected".into();
            assert!(service.access_query(q.to_string().as_bytes()).is_none());
            q["target"].as_object_mut().unwrap().remove(key);
            q["target"]["agent"] = "codex".into();
            q["target"]["project_id"] = P.into();
            q["target"]["operation"] = "board.start".into();
        }
        service.call(
            json!({"action":"restart","epoch":epoch})
                .to_string()
                .as_bytes(),
            false,
        );
        assert!(service.access_query(q.to_string().as_bytes()).is_none());
    }
}
