use super::super::tests::{setup_tool, target};
use super::*;
use crate::delegation::Desktop;
fn fixture(dir: &Path, id: &str) -> Result<(Desktop, Request)> {
    let (mut l, d, r) = setup_tool(dir, target(), Capability::CodexNativeCheck)?;
    let k = r.intent()?;
    l.record(&k, Event::Approved, [7; 32], || true)?;
    l.receipt(
        &k,
        Launch {
            pid: 77,
            created: 9,
        },
        [3; 32],
        || true,
    )?;
    let tag = Sha256::new()
        .chain_update(k.execution)
        .chain_update(k.device)
        .chain_update(k.workspace)
        .chain_update(k.digest)
        .chain_update(id.as_bytes())
        .finalize()
        .into();
    l.save_answer(&k, Some(tag), 42, || true)?;
    for (seq, _) in l.pending(&k)? {
        l.acknowledge(&k, seq)?
    }
    Ok((d, r))
}
#[test]
fn no_guess_no_reroute_no_second_send() -> Result<()> {
    let id = uuid([12; 16]);
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let (_d, r) = fixture(dir, &id)?;
    let ids = [id.as_str()];
    for (candidates, version) in [
        (&ids[..], "changed"),
        (&[id.as_str(), id.as_str()][..], VERSION),
        (&[uuid([11; 16]).as_str()][..], VERSION),
        (&[][..], VERSION),
    ] {
        assert!(checked(dir, r, candidates, version, || true, |_, _| panic!()).is_err())
    }
    assert!(checked(dir, r, &ids, VERSION, || false, |_, _| panic!()).is_err());
    assert!(
        checked(
            dir,
            r,
            &ids,
            VERSION,
            || true,
            |op, _| {
                assert_eq!(op, "thread/read");
                Ok(json!({"thread":{"id":id,"status":{"type":"active"}}}))
            }
        )
        .is_err()
    );
    let mut sends = 0;
    for _ in 0..2 {
        let v = checked(
            dir,
            r,
            &ids,
            VERSION,
            || true,
            |op, _| match op {
                "thread/read" => Ok(json!({"thread":{"id":id,"status":{"type":"idle"}}})),
                "thread/resume" => {
                    assert_eq!(
                        receipt(&reader(dir)?, target().execution)?["status"],
                        "requested"
                    );
                    sends += 1;
                    Err("timeout private-canary".into())
                }
                _ => panic!(),
            },
        )?;
        assert_eq!(v["status"], "unknown");
        assert!(!v.to_string().contains(&id) && !v.to_string().contains("private-canary"));
    }
    assert_eq!(sends, 1);
    Ok(())
}
#[test]
#[ignore = "explicit, local pinned Codex only. Isolated empty thread, no model turn"]
fn codex_connected_receipt() -> Result<()> {
    use std::os::windows::process::CommandExt;
    use std::{
        io::{BufRead, BufReader, Write},
        process::{Command, Stdio},
    };
    let pkg = Package::verify(Tool::Codex)?;
    let temp = tempfile::tempdir()?;
    let state = tempfile::tempdir()?;
    let home = temp.path();
    let mut command = Command::new(pkg.executable());
    command
        .env_clear()
        .current_dir(home)
        .creation_flags(0x08000000);
    for k in ["SystemRoot", "WINDIR", "TEMP", "TMP", "PATH"] {
        if let Some(v) = std::env::var_os(k) {
            command.env(k, v);
        }
    }
    for k in [
        "USERPROFILE",
        "HOME",
        "APPDATA",
        "LOCALAPPDATA",
        "CODEX_HOME",
    ] {
        command.env(k, home);
    }
    let mut child = command
        .env("OTEL_SDK_DISABLED", "true")
        .args(["app-server", "--listen", "stdio://"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let result = (|| -> Result<()> {
        let mut input = child.stdin.take().ok_or("stdin")?;
        let mut out = BufReader::new(child.stdout.take().ok_or("stdout")?);
        let mut seq = 0;
        let mut call = |op: &str, params: Value| -> Result<Value> {
            seq += 1;
            let mut msg = json!({"method":op,"params":params});
            if op != "initialized" {
                msg["id"] = json!(seq)
            }
            writeln!(input, "{msg}")?;
            input.flush()?;
            if op == "initialized" {
                return Ok(Value::Null);
            }
            for _ in 0..64 {
                let mut line = String::new();
                if out.read_line(&mut line)? == 0 || line.len() > 1024 * 1024 {
                    break;
                }
                let v: Value = serde_json::from_str(&line)?;
                if v["id"] == seq {
                    if v["result"].is_null() {
                        return Err(format!("rejected {op}").into());
                    }
                    return Ok(v["result"].clone());
                }
            }
            Err("missing response".into())
        };
        let hello = call(
            "initialize",
            json!({"clientInfo":{"name":"deck_validation","version":"1"}}),
        )?;
        if !hello["userAgent"]
            .as_str()
            .is_some_and(|v| v.contains(VERSION))
        {
            return Err("unexpected version".into());
        }
        call("initialized", json!({}))?;
        let seed = call(
            "thread/start",
            json!({"cwd":home,"sandbox":"read-only","approvalPolicy":"never","ephemeral":false}),
        )?;
        let id = seed["thread"]["id"].as_str().ok_or("no test thread")?;
        call(
            "thread/name/set",
            json!({"threadId":id,"name":"Deck synthetic fixture"}),
        )?;
        let (_d, request) = fixture(state.path(), id)?;
        let sel = || Selection {
            request,
            candidates: &[],
            version: VERSION,
            package: &pkg,
        };
        let result = transfer(
            state.path(),
            Selection {
                candidates: &[id],
                ..sel()
            },
            || true,
            &mut call,
        )?;
        if result["status"] != "received" || result.to_string().contains(id) {
            return Err("receipt not verified".into());
        }
        let replay = transfer(
            state.path(),
            Selection {
                candidates: &[id],
                ..sel()
            },
            || true,
            |_, _| panic!(),
        )?;
        if replay != result {
            return Err("duplicate".into());
        }
        Ok(())
    })();
    let _ = child.kill();
    child.wait()?;
    result
}

#[test]
fn second_view_and_revocation_during_resume_cannot_send() -> Result<()> {
    let id = uuid([12; 16]);
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let (mut owner, r) = fixture(dir, &id)?;
    let ids = [id.as_str()];
    let mut dispatched = 0;
    let result = checked(
        dir,
        r,
        &ids,
        VERSION,
        || true,
        |op, _| {
            match op {
                "thread/read" => {}
                "thread/resume" => {
                    dispatched += 1;
                    let other = checked(
                        dir,
                        r,
                        &ids,
                        VERSION,
                        || true,
                        |_, _| panic!("duplicate request"),
                    )?;
                    assert_eq!(other["status"], "requested");
                    owner.revoke(r.grant)?;
                }
                _ => panic!("cannot send after revocation"),
            }
            Ok(json!({"thread":{"id":id,"status":{"type":"idle"}}}))
        },
    );
    assert!(result.is_err());
    assert_eq!(dispatched, 1);
    assert_eq!(
        receipt(&reader(dir)?, target().execution)?["status"],
        "unknown"
    );
    Ok(())
}
