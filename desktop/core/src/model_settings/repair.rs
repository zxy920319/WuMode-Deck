//! Device-local purpose binding. A model selection never conveys tool rights.
//! A permit is tied to this OS account, pinned adapter and chosen route.
pub mod agent;
use super::{Protocol, Use, read};
use crate::{
    Result,
    coordinator::local_data,
    store,
    tools::{Tool, harness, package},
};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    #[default]
    Default,
    Codex,
    Disabled,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Default,
    Codex,
    Disable,
    Revoke,
    AllowDay,
    AllowContinuous,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub action: Action,
    pub revision: u32,
    pub request_id: [u8; 16],
}

#[derive(Default, Serialize, Deserialize)]
struct Binding {
    choice: Choice,
    revision: u32,
    grant: Option<Grant>,
}
#[derive(Serialize, Deserialize)]
struct Grant {
    until: u64,
    account: [u8; 32],
    default_revision: Option<u32>,
    version: String,
}
#[derive(Serialize)]
pub struct View {
    pub revision: u32,
    pub choice: Choice,
    pub state: &'static str,
    pub provider: Option<&'static str>,
    pub executor: Option<&'static str>,
    pub version: Option<&'static str>,
    pub destination: Option<&'static str>,
    pub expires_at: Option<u64>,
    pub scope: Option<&'static str>,
    pub device: &'static str,
    pub purpose: &'static str,
    pub program_repairs: bool,
}
struct Route {
    codex: bool,
    default_revision: Option<u32>,
    account: Option<[u8; 32]>,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn version() -> &'static str {
    Tool::Codex.profile().unwrap().0
}
fn account() -> Option<[u8; 32]> {
    // Bind the login environment without opening, parsing or copying credentials.
    let home = package::profile().ok()?;
    let file = std::fs::symlink_metadata(home.join(".codex/auth.json")).ok()?;
    if !file.is_file() {
        return None;
    }
    let mut h = Sha256::new();
    h.update(home.as_os_str().as_encoded_bytes());
    h.update(
        file.modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_nanos()
            .to_le_bytes(),
    );
    Some(h.finalize().into())
}
fn route(dir: &Path, choice: Choice, full: bool) -> Result<Route> {
    let (codex, default_revision) = match choice {
        Choice::Disabled => (false, None),
        Choice::Codex => (true, None),
        Choice::Default => {
            let s = read(dir, Use::Default)?;
            (
                s.preference.is_some_and(|p| p.protocol == Protocol::Codex),
                Some(s.revision),
            )
        }
    };
    let account = if codex && (!full || harness::context_codex_ready()) {
        account()
    } else {
        None
    };
    Ok(Route {
        codex,
        default_revision,
        account,
    })
}
fn connection(dir: &Path) -> Result<rusqlite::Connection> {
    let c = store::control(dir)?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS repair_binding(id INTEGER PRIMARY KEY CHECK(id=1), sealed BLOB NOT NULL);
 CREATE TABLE IF NOT EXISTS repair_decision(id BLOB PRIMARY KEY, action TEXT NOT NULL,expected INTEGER NOT NULL, resulting INTEGER NOT NULL,at INTEGER NOT NULL)")?;
    Ok(c)
}
fn entropy(dir: &Path) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"deck/repair/v1");
    h.update(dir.as_os_str().as_encoded_bytes());
    h.finalize().into()
}
fn load(dir: &Path, c: &rusqlite::Connection) -> Result<Binding> {
    let raw: Option<Vec<u8>> = c
        .query_row("SELECT sealed FROM repair_binding WHERE id=1", [], |row| {
            row.get(0)
        })
        .optional()?;
    match raw {
        None => Ok(Binding::default()),
        Some(b) => Ok(serde_json::from_slice(&local_data(
            entropy(dir),
            &b,
            false,
        )?)?),
    }
}
fn project(b: &Binding, r: &Route, at: u64) -> View {
    let grant = b.grant.as_ref();
    let state = if b.choice == Choice::Disabled {
        "disabled"
    } else if !r.codex {
        "analysis_only"
    } else if r.account.is_none() {
        "executor_unavailable"
    } else if let Some(g) = grant {
        if g.until <= at {
            "expired"
        } else if g.default_revision != r.default_revision
            || Some(g.account) != r.account
            || g.version != version()
        {
            "identity_changed"
        } else {
            "authorized"
        }
    } else {
        "permission_required"
    };
    View {
        revision: b.revision,
        choice: b.choice,
        state,
        provider: r.codex.then_some("OpenAI"),
        executor: r.codex.then_some("Codex"),
        version: r.codex.then_some(version()),
        destination: r.codex.then_some("OpenAI via local Codex login"),
        expires_at: grant.map(|g| g.until),
        scope: (state == "authorized").then_some("isolated_host_reference"),
        device: "local",
        purpose: "doctor",
        program_repairs: true,
    }
}
pub fn status(dir: &Path) -> Result<View> {
    let c = connection(dir)?;
    let b = load(dir, &c)?;
    let r = route(dir, b.choice, true)?;
    if load(dir, &c)?.revision != b.revision {
        return Err("stale_target".into());
    }
    Ok(project(&b, &r, now()))
}
fn commit(dir: &Path, change: Change, owner: bool, r: &Route, at: u64) -> Result<()> {
    if change.request_id == [0; 16]
        || matches!(change.action, Action::AllowDay | Action::AllowContinuous) && !owner
    {
        return Err("denied".into());
    }
    let mut c = connection(dir)?;
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut b = load(dir, &tx)?;
    let action = serde_json::to_string(&change.action)?;
    let prior: Option<(String, u32)> = tx
        .query_row(
            "SELECT action,expected FROM repair_decision WHERE id=?",
            [change.request_id.as_slice()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some(pair) = prior {
        if pair != (action, change.revision) {
            return Err("invalid_request".into());
        }
        return Ok(());
    }
    if b.revision != change.revision {
        return Err("stale_target".into());
    }
    b.grant = None;
    match change.action {
        Action::Default => b.choice = Choice::Default,
        Action::Codex => b.choice = Choice::Codex,
        Action::Disable => b.choice = Choice::Disabled,
        Action::Revoke => {}
        Action::AllowDay | Action::AllowContinuous => {
            if !r.codex || b.choice == Choice::Disabled {
                return Err("denied".into());
            }
            b.grant = Some(Grant {
                until: if change.action == Action::AllowContinuous {
                    253402214400
                } else {
                    at + 86400
                },
                account: r.account.ok_or("denied")?,
                default_revision: r.default_revision,
                version: version().into(),
            })
        }
    }
    b.revision = b.revision.checked_add(1).ok_or("stale_target")?;
    let bytes = local_data(entropy(dir), &serde_json::to_vec(&b)?, true)?;
    tx.execute("INSERT OR REPLACE INTO repair_binding VALUES(1,?)", [bytes])?;
    tx.execute(
        "INSERT INTO repair_decision VALUES(?,?,?,?,?)",
        params![
            change.request_id.as_slice(),
            action,
            change.revision,
            b.revision,
            at
        ],
    )?;
    tx.commit()?;
    Ok(())
}
pub fn update(dir: &Path, change: Change, owner_confirmed: impl FnOnce() -> bool) -> Result<View> {
    let b = load(dir, &connection(dir)?)?;
    let granting = matches!(change.action, Action::AllowDay | Action::AllowContinuous);
    let r = route(dir, b.choice, granting)?;
    commit(dir, change, granting && owner_confirmed(), &r, now())?;
    status(dir)
}
/// The worker captures a revision once and checks this before each effect.
pub fn active(dir: &Path, revision: u32) -> bool {
    let check = || -> Result<bool> {
        let b = load(dir, &connection(dir)?)?;
        Ok(b.revision == revision
            && project(&b, &route(dir, b.choice, false)?, now()).state == "authorized")
    };
    check().unwrap_or(false)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn binding_restart_expiry_identity_revocation() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let mut r = Route {
            codex: true,
            default_revision: None,
            account: Some([9; 32]),
        };
        let change = |id, revision, action| Change {
            action,
            revision,
            request_id: [id; 16],
        };
        commit(dir, change(1, 0, Action::Codex), false, &r, 100)?;
        let view =
            |r: &Route, at| -> Result<View> { Ok(project(&load(dir, &connection(dir)?)?, r, at)) };
        assert_eq!(view(&r, 100)?.state, "permission_required");
        let allow = change(2, 1, Action::AllowDay);
        assert!(commit(dir, allow, false, &r, 100).is_err());
        commit(dir, allow, true, &r, 100)?;
        commit(dir, allow, true, &r, 103)?;
        assert_eq!(view(&r, 101)?.state, "authorized");
        assert_eq!(view(&r, 86500)?.state, "expired");
        r.account = Some([8; 32]);
        assert_eq!(view(&r, 103)?.state, "identity_changed");
        commit(dir, change(3, 2, Action::Revoke), false, &r, 104)?;
        assert_eq!(view(&r, 105)?.scope, None);
        assert!(commit(dir, change(4, 2, Action::Codex), false, &r, 105).is_err());
        commit(dir, change(5, 3, Action::Disable), false, &r, 106)?;
        assert_eq!(view(&r, 107)?.state, "disabled");
        assert!(!active(dir, 2));
        Ok(())
    }

    #[test]
    #[ignore = "Explicit local Codex preflight on an isolated database"]
    fn local_codex_preflight() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let selected = update(
            dir,
            Change {
                request_id: [1; 16],
                action: Action::Codex,
                revision: 0,
            },
            || false,
        )?;
        assert_eq!(selected.state, "permission_required");
        let granted = update(
            dir,
            Change {
                request_id: [2; 16],
                action: Action::AllowDay,
                revision: 1,
            },
            || true,
        )?;
        assert_eq!(granted.state, "authorized");
        assert!(active(dir, granted.revision));
        let revoke = update(
            dir,
            Change {
                request_id: [3; 16],
                action: Action::Revoke,
                revision: 2,
            },
            || false,
        )?;
        assert!(!active(dir, granted.revision));
        assert_eq!(revoke.state, "permission_required");
        Ok(())
    }
}
