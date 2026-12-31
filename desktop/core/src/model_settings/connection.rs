//! Explicit one-shot connection checks. The webview never supplies a prompt or credentials.
use super::{Preference, Protocol, Saved, Use, cpu};
use crate::{
    explanation::{Facts, Source},
    tools::{Tool, harness, package::Package},
};
use std::path::Path;

fn resolve(dir: &Path, p: &Preference, purpose: Option<Use>) -> crate::Result<(u32, Saved)> {
    p.validate()?;
    let encoded = serde_json::to_vec(p)?;
    if let Some(purpose) = purpose {
        let saved = super::read(dir, purpose)?;
        if !saved.invalid
            && saved
                .preference
                .as_ref()
                .is_some_and(|v| serde_json::to_vec(v).ok().as_ref() == Some(&encoded))
        {
            return Ok((0, saved));
        }
        return Err("settings changed".into());
    }
    if matches!(p.protocol, Protocol::Ollama | Protocol::OpenAiCompatible)
        && !super::catalog(dir, None)?
            .iter()
            .any(|v| serde_json::to_vec(v).ok().as_ref() == Some(&encoded))
    {
        return Err("unknown service".into());
    }
    Ok((
        0,
        Saved {
            revision: 1,
            slot: None,
            invalid: false,
            preference: Some(serde_json::from_slice(&encoded)?),
        },
    ))
}

pub fn check(
    dir: &Path,
    p: Preference,
    purpose: Option<Use>,
    active: impl Fn() -> bool,
    review: impl FnOnce(&str) -> bool,
) -> Result<(), &'static str> {
    resolve(dir, &p, purpose).map_err(|_| "settings")?;
    if p.protocol == Protocol::Codex {
        let package = Package::verify(Tool::Codex).map_err(installation)?;
        match harness::check_native(&package).map_err(harness::probe_failure)? {
            harness::Preflight::Codex { flags: false, diag, .. } => return Err(match diag {
                harness::Diagnostic::Timeout => "timeout",
                harness::Diagnostic::Offline => "offline",
                harness::Diagnostic::Arguments => "unsupported",
                _ => "provider",
            }),
            harness::Preflight::Codex {
                login_error: Some(reason),
                ..
            } => return Err(reason),
            _ => {}
        }
    } else {
        p.check_native().map_err(installation)?;
    }
    let question = r#"Return only {"decision":"OK","evidence":"OK","limits":"OK","next":"OK"}"#;
    let subject = cpu::Subject {
        source: Source::Home,
        target: [1; 16],
        facts: Facts::ConnectionTest,
        label: "AI 连接测试",
        question,
        prompt: question.to_owned(),
    };
    cpu::reviewed(
        dir,
        1,
        subject,
        || resolve(dir, &p, purpose),
        active,
        review,
    )
    .map(|_| ())
}
fn installation(e: Box<dyn std::error::Error + Send + Sync>) -> &'static str {
    if e.downcast_ref::<std::io::Error>()
        .is_some_and(|x| x.kind() == std::io::ErrorKind::NotFound)
    {
        "missing"
    } else if e.to_string() == "selected CLI unavailable" {
        "unsupported"
    } else {
        "installation"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unsaved_service_and_stale_selection_before_any_send() {
        let dir = tempfile::tempdir().unwrap();
        for purpose in [None, Some(Use::Default)] {
            let p = Preference {
                protocol: Protocol::Ollama,
                endpoint: "http://127.0.0.1:11434".into(),
                model: "example".into(),
                timeout_seconds: 30,
                credential: super::super::Credential::Anonymous,
            };
            assert_eq!(
                check(dir.path(), p, purpose, || true, |_| panic!("unknown route")),
                Err("settings")
            );
        }
    }
}

pub fn login_codex() -> crate::Result<()> {
    let package = Package::verify(Tool::Codex)?;
    package.recheck()?;
    let temp = tempfile::tempdir()?;
    let mut child = std::process::Command::new(package.executable())
        .current_dir(temp.path())
        .arg("login")
        .spawn()?;
    drop(package);
    std::thread::spawn(move || {
        let _dir = temp;
        let _ = child.wait();
    });
    Ok(())
}
