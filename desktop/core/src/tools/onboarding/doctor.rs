use super::*;
use crate::Result;
use crate::model_settings::assistant::doctor::Query;
use serde_json::json;

fn args<'a>(q: &'a Query, device: &'a str) -> Result<Vec<&'a str>> {
    let mut args = vec!["--session", "wumode-doctor"];
    if !q.project.is_empty() {
        if !valid(&q.project) || !valid(device) {
            return Err("scope".into());
        }
        args.extend(["--device", device, "--project", &q.project]);
    } else if !device.is_empty() {
        return Err("scope".into());
    }
    args.push("doctor");
    match q.action.as_str() {
        "history" => args.push("history"),
        "status" | "cancel" | "resume" if valid(&q.run) => {
            args.extend([q.action.as_str(), q.run.as_str()])
        }
        "check" | "repair" => {
            let project = matches!(
                q.operation.as_str(),
                "status" | "capabilities" | "memory.status" | "memory.local-charter" | "repository"
            );
            if !(project && !q.project.is_empty()
                || matches!(
                    q.operation.as_str(),
                    "all"
                        | "cli"
                        | "skills"
                        | "cursor.hook"
                        | "workspace.open"
                        | "deck.status"
                        | "deck.capabilities"
                ))
            {
                return Err("operation".into());
            }
            if q.action == "repair" {
                if !valid(&q.run) {
                    return Err("run".into());
                }
                args.push("repair");
            }
            if q.operation == "all" && q.action == "repair" {
                args.push("--all")
            } else if q.operation != "all" {
                args.extend(["--for", &q.operation])
            } else {
                return Err("scope".into());
            }
            if q.action == "repair" {
                args.extend(["--run-id", &q.run])
            }
        }
        _ => return Err("action".into()),
    }
    Ok(args)
}
pub(crate) fn invoke(q: &Query, device: &str) -> Result<Value> {
    with_home(q, device, &profile()?)
}
fn with_home(q: &Query, device: &str, home: &Path) -> Result<Value> {
    let argv = args(q, device)?;
    let dir = tempfile::tempdir()?;
    let mut client = Client::pinned(home, crate::names::cli_image(home), dir.path())?;
    // PathBuf::join("") retains a trailing separator. The CLI compares the
    // profile root literally when checking every ancestor of a protected file.
    client
        .env
        .insert("USERPROFILE".into(), home.to_str().ok_or("profile")?.into());
    // Resolve only the pinned installation in this isolated child, never a caller's PATH.
    let bin = client
        .image
        .parent()
        .ok_or("installation")?
        .to_str()
        .ok_or("profile")?;
    client
        .env
        .insert("PATH".into(), format!("{};{}", bin, client.env["PATH"]));
    let out = client.run(&argv, b"", 420)?;
    if out.code != 0 {
        return Err("check client version or prior run".into());
    }
    crate::unique::check(&out.stdout)?;
    let v: Value = serde_json::from_slice(&out.stdout)?;
    if q.action == "history" {
        return Ok(json!(
            v.as_array()
                .ok_or("history")?
                .iter()
                .take(30)
                .collect::<Vec<_>>()
        ));
    }
    if q.action == "check" {
        if v["operation"] != q.operation {
            return Err("operation".into());
        }
    } else if v["run_id"] != q.run || !v["items"].is_array() {
        return Err("run".into());
    }
    if !q.project.is_empty()
        && (v["scope"]["project_id"] != q.project || v["scope"]["device_id"] != device)
    {
        return Err("route".into());
    }
    Ok(v)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "explicit pinned Client test build only"]
    fn doctor_client_fixture() -> Result<()> {
        use crate::model_settings::assistant::id;
        use std::{
            fs,
            io::Write,
            process::{Command, Stdio},
        };
        let temp = tempfile::tempdir()?;
        let home = temp.path();
        let image = home.join(".local/bin/wumode.exe");
        for name in [".local/bin", ".cursor", "AppData/Roaming", "AppData/Local"] {
            fs::create_dir_all(home.join(name))?;
        }
        fs::copy(std::env::var("WUMODE_FIXTURE_CLI")?, &image)?;
        let cwd = tempfile::tempdir()?;
        let _verified = Client::pinned(home, image.clone(), cwd.path())?;
        let child = |args: &[&str]| -> Result<Command> {
            let mut cmd = Command::new(&image);
            cmd.current_dir(home)
                .env_clear()
                .envs(environment(home)?)
                .env("USERPROFILE", home)
                .args(args);
            Ok(cmd)
        };
        let hook = home.join(".cursor/hooks.json");
        let command = format!(
            r#""{}" hook session-start --harness cursor"#,
            image.to_str().unwrap().replace('\\', "/")
        );
        let cfg =
            json!({"version":1,"hooks":{"sessionStart":[{"type":"command","command":command}]}});
        fs::write(&hook, serde_json::to_vec(&cfg)?)?;
        let protected = child(&[
            "--session",
            "cursor:fixture",
            "doctor",
            "protect",
            "--for",
            "hook",
        ])?
        .output()?;
        assert!(
            protected.status.success(),
            "{}",
            String::from_utf8_lossy(&protected.stderr)
        );
        fs::rename(&hook, home.join(".cursor/saved"))?;
        let device = id()?;
        let mut q = Query {
            action: "check".into(),
            project: id()?,
            operation: "cursor.hook".into(),
            run: id()?,
            ..Default::default()
        };
        // Optional isolated Hub test bridge. Exchange offers and redacted
        // receipts only. The profile, binaries and hook remain fixture-owned.
        use crate::model_settings::assistant::doctor::{query, summary};
        let bridge = std::env::var("WUMODE_FIXTURE_OFFERS").as_deref() == Ok("1");
        let read_offer = || -> Result<Value> {
            let mut line = String::new();
            std::io::stdin().read_line(&mut line)?;
            Ok(serde_json::from_str(&line)?)
        };
        let mut offer = Value::Null;
        let mut device = device;
        if bridge {
            let envelope = read_offer()?;
            device = envelope["device"].as_str().ok_or("device")?.into();
            offer = envelope["offer"].clone();
            q = query(envelope["project"].as_str().ok_or("project")?, &offer)?;
            assert_eq!(q.action, "repair");
            q.action = "check".into();
        }
        assert_eq!(with_home(&q, &device, home)?["code"], "HOOK_MISSING");
        assert!(!hook.exists());
        q.action = "repair".into();
        let result = with_home(&q, &device, home)?;
        assert_eq!(result["items"][0]["state"], "awaiting_event");
        assert_eq!(
            with_home(&q, &device, home)?["items"][0]["request_id"],
            result["items"][0]["request_id"]
        );
        if bridge {
            println!("receipt {}", summary(&offer, &result));
            std::io::stdout().flush()?;
            offer = read_offer()?;
            let resume = query(&q.project, &offer)?;
            assert_eq!(resume.action, "resume");
            assert_eq!(resume.run, q.run);
            q = resume;
        }
        let restored: Value = serde_json::from_slice(&fs::read(&hook)?)?;
        assert_eq!(restored, cfg);
        let mut host = child(&["hook", "session-start", "--harness", "cursor"])?
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        host.stdin.take().unwrap().write_all(&serde_json::to_vec(
            &json!({"hook_event_name":"sessionStart","conversation_id":"fixture","cwd":home}),
        )?)?;
        let reply = host.wait_with_output()?;
        assert!(
            reply.status.success()
                && serde_json::from_slice::<Value>(&reply.stdout)?["additional_context"]
                    .is_string()
        );
        q.action = "resume".into();
        let resumed = with_home(&q, &device, home)?;
        assert_eq!(resumed["items"][0]["state"], "verified");
        if bridge {
            println!("receipt {}", summary(&offer, &resumed));
        }
        q.action = "history".into();
        let history = with_home(&q, &device, home)?;
        assert_eq!(history[0]["run_id"], q.run);
        assert_eq!(history[0]["state"], "complete");
        println!("verified one Client run through Deck {}", q.run);
        fs::remove_file(&hook)?;
        q.run = id()?;
        q.action = "repair".into();
        assert_eq!(
            with_home(&q, &device, home)?["items"][0]["state"],
            "awaiting_event"
        );
        q.action = "cancel".into();
        assert_eq!(with_home(&q, &device, home)?["cancel_requested"], true);
        q.action = "resume".into();
        let cancelled = with_home(&q, &device, home)?;
        assert_eq!(cancelled["state"], "cancelled");
        assert_eq!(cancelled["items"][0]["rollback"], "restored");
        assert!(!hook.exists());
        Ok(())
    }
    #[test]
    fn bounded_argv() {
        let mut q = Query {
            action: "repair".into(),
            operation: "skills".into(),
            run: crate::model_settings::assistant::id().unwrap(),
            ..Default::default()
        };
        assert_eq!(
            args(&q, "").unwrap()[..7],
            [
                "--session",
                "wumode-doctor",
                "doctor",
                "repair",
                "--for",
                "skills",
                "--run-id"
            ]
        );
        q.operation = "--all".into();
        assert!(args(&q, "").is_err());
        q.action = "protect".into();
        assert!(args(&q, "").is_err());
        q.action = "resume".into();
        q.run = "foreign".into();
        assert!(args(&q, "").is_err());
    }
}
