//! A connection belongs to the initial request, independent of the window
//! or conversation. Only the native process sees the protected verifier.
use super::*;
use crate::{
    coordinator::local_data,
    model_settings::assistant::{deck_hub, set_deck_hub},
};
use sha2::{Digest, Sha256};
use std::{fs, io::Write};

#[derive(Serialize, Deserialize)]
struct Pending {
    origin: String,
    proof: [u8; 32],
    previous: Option<String>,
}
fn file(dir: &Path) -> PathBuf {
    dir.join("pending-connection.dpapi")
}
fn entropy() -> [u8; 32] {
    Sha256::digest("WuMode Deck pending connection").into()
}
pub fn has_pair(dir: &Path) -> bool {
    file(dir).is_file()
}

fn read(dir: &Path) -> Result<Pending> {
    let bytes = fs::read(file(dir)).map_err(|_| "storage")?;
    let plain = local_data(entropy(), &bytes, false).map_err(|_| "storage")?;
    let state: Pending = serde_json::from_slice(&plain).map_err(|_| "storage")?;
    if !trusted_origin(&state.origin) {
        return Err("origin");
    }
    Ok(state)
}
fn request(dir: &Path, origin: &str) -> Result<Pending> {
    if !trusted_origin(origin) {
        return Err("origin");
    }
    if has_pair(dir) {
        let saved = read(dir)?;
        if saved.origin == origin {
            return Ok(saved);
        }
        return Err("other_hub");
    }
    let pending = Pending {
        origin: origin.into(),
        proof: crate::model_settings::assistant::random::<32>().map_err(|_| "client")?,
        previous: deck_hub(dir).map_err(|_| "storage")?,
    };
    let bytes = serde_json::to_vec(&pending).map_err(|_| "storage")?;
    let sealed = local_data(entropy(), &bytes, true).map_err(|_| "storage")?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| "storage")?;
    tmp.write_all(&sealed).map_err(|_| "storage")?;
    tmp.as_file().sync_all().map_err(|_| "storage")?;
    tmp.persist_noclobber(file(dir)).map_err(|_| "storage")?;
    Ok(pending)
}
pub fn cancel_pair(dir: &Path) -> Result<()> {
    match fs::remove_file(file(dir)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("storage"),
    }
}
pub fn pair(
    dir: &Path,
    origin: &str,
    begin: impl FnOnce(&str) -> Result<()>,
    live: impl Fn() -> bool,
) -> Result<String> {
    let home = profile().map_err(|_| "client")?;
    pair_with(
        dir,
        &home,
        &crate::names::cli_image(&home),
        origin,
        false,
        begin,
        live,
    )
}
pub fn resume_pair(dir: &Path, live: impl Fn() -> bool) -> Result<String> {
    let state = read(dir)?;
    let home = profile().map_err(|_| "client")?;
    pair_with(
        dir,
        &home,
        &crate::names::cli_image(&home),
        &state.origin,
        true,
        |_| Ok(()),
        live,
    )
}

pub(super) fn pair_with(
    dir: &Path,
    home: &Path,
    image: &Path,
    origin: &str,
    background: bool,
    begin: impl FnOnce(&str) -> Result<()>,
    live: impl Fn() -> bool,
) -> Result<String> {
    let cwd = tempfile::tempdir().map_err(|_| "directory")?;
    let client = Client::pinned(home, image.to_owned(), cwd.path())?;
    let state = if background {
        read(dir)?
    } else {
        request(dir, origin)?
    };
    if state.origin != origin || deck_hub(dir).map_err(|_| "storage")? != state.previous {
        cancel_pair(dir)?;
        return Err("changed");
    }
    let device = exchange(&state, background, begin, &live, || {
        let out = client
            .run(&["connect", origin, "--deck-poll"], &state.proof, 25)
            .map_err(|_| "retry")?;
        if out.code != 0 || out.diagnostics != 0 {
            return Err("exchange");
        }
        serde_json::from_slice(&out.stdout).map_err(|_| "retry")
    });
    if device == Err("closed") {
        cancel_pair(dir)?
    }
    let device = device?;
    if !live() || read(dir)?.proof != state.proof {
        return Err("cancelled");
    }
    if deck_hub(dir).map_err(|_| "storage")? != state.previous {
        return Err("changed");
    }
    set_deck_hub(dir, origin, Some(&device)).map_err(|_| "changed")?;
    cancel_pair(dir)?;
    let _ = client.run(&["connect", origin, "--deck-finish"], &state.proof, 5);
    Ok(device)
}
fn exchange(
    state: &Pending,
    background: bool,
    begin: impl FnOnce(&str) -> Result<()>,
    live: impl Fn() -> bool,
    mut poll: impl FnMut() -> Result<Value>,
) -> Result<String> {
    let mut start = Some(begin);
    while live() {
        let reply = match poll() {
            Ok(reply) => reply,
            Err("retry") => serde_json::json!({"reason":"retry"}),
            Err(e) => return Err(e),
        };
        if !live() {
            break;
        }
        if reply["pending"] == true {
            if background {
                return Err("waiting");
            }
            if let Some(open) = start.take() {
                open(&format!("{:x}", Sha256::digest(state.proof)))?
            }
        } else if let Some(reason) = reply["reason"].as_str() {
            match reason {
                "closed" => return Err("closed"),
                "empty_workspace" => return Err("empty_workspace"),
                "retry" if !background => {}
                "retry" => return Err("retry"),
                _ => return Err("exchange"),
            }
        } else {
            return reply["device_id"]
                .as_str()
                .filter(|v| valid(v))
                .map(str::to_owned)
                .ok_or("exchange");
        }
        for _ in 0..10 {
            if !live() {
                return Err("cancelled");
            }
            #[cfg(not(test))]
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    Err("cancelled")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn protected_request_survives_restart_and_cancel() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        let hub = "https://hub.example";
        let state = request(d, hub).unwrap();
        assert_eq!(request(d, hub).unwrap().proof, state.proof);
        assert!(request(d, "https://other.example").is_err());
        assert!(
            !fs::read(file(d))
                .unwrap()
                .windows(32)
                .any(|s| s == state.proof)
        );
        assert_eq!(
            exchange(
                &state,
                true,
                |_| panic!(),
                || true,
                || Ok(json!({"pending":true}))
            ),
            Err("waiting")
        );
        let id = thread().unwrap();
        assert_eq!(
            exchange(
                &read(d).unwrap(),
                true,
                |_| panic!(),
                || true,
                || Ok(json!({"device_id":id}))
            )
            .unwrap(),
            id
        );
        cancel_pair(d).unwrap();
        assert!(!has_pair(d));
        assert_ne!(request(d, hub).unwrap().proof, state.proof);
    }
    #[test]
    fn interruption_does_not_repeat_browser_or_ignore_revocation() {
        let state = Pending {
            origin: "https://h.test".into(),
            proof: [7; 32],
            previous: None,
        };
        let mut calls = 0;
        let mut opened = 0;
        let result = exchange(
            &state,
            false,
            |_| {
                opened += 1;
                Ok(())
            },
            || true,
            || {
                calls += 1;
                match calls {
                    1 | 3 => Ok(json!({"pending":true})),
                    2 => Err("retry"),
                    _ => Ok(json!({"reason":"closed"})),
                }
            },
        );
        assert_eq!((result, opened, calls), (Err("closed"), 1, 4));
        assert_eq!(
            exchange(&state, false, |_| panic!(), || false, || panic!()),
            Err("cancelled")
        );
    }
}
