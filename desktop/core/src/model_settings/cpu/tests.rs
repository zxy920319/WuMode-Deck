use super::*;
use std::net::TcpListener;
fn rows() -> [Reading; 3] {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    [0, 1, 2].map(|i| Reading {
        reduced_rate: false,
        generation: 8,
        device: "local",
        source: "Win32",
        at_ms: now - i * 1000,
        ttl_ms: 6000,
        cpu_percent: Some([10., 70., 20.][i as usize]),
        available_bytes: Some(888888),
        total_bytes: None,
        process_count: None,
        volume: None,
        receive_bps: None,
        send_bps: None,
        services: None,
        service_sequence: 0,
        service_status: "",
        performance: None,
    })
}
fn settings(server: &TcpListener, protocol: Protocol) -> Preference {
    Preference {
        protocol,
        endpoint: format!("http://{}", server.local_addr().unwrap()),
        model: "demo:7b".into(),
        timeout_seconds: 3,
        credential: Credential::Anonymous,
    }
}
#[test]
fn temporary_model_does_not_replace_agent_or_fall_back() -> crate::Result<()> {
    use super::super::{catalog, open, read, space};
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    assert!(space::choices(dir)?.is_empty());
    // An isolated account fixture. Listing it must never launch a process.
    let agent = Preference {
        protocol: Protocol::Codex,
        endpoint: "codex://local".into(),
        model: "Codex (OpenAI)".into(),
        credential: Credential::Anonymous,
        timeout_seconds: 90,
    };
    let db = open(dir)?;
    db.execute(
        "INSERT INTO model_preferences VALUES('ticket_review',1,?)",
        [serde_json::to_string(&agent)?],
    )?;
    assert!(space::choices(dir)?.is_empty());
    db.execute(
        "INSERT INTO model_preferences VALUES('default',1,?)",
        [serde_json::to_string(&agent)?],
    )?;
    let only = space::choices(dir)?;
    assert_eq!(only.len(), 1);
    assert!(only[0].preferred && only[0].destination == "OpenAI");
    let server = TcpListener::bind("127.0.0.1:0")?;
    let model = settings(&server, Protocol::Ollama);
    db.execute(
        "INSERT INTO ai_catalog(preference) VALUES(?)",
        [serde_json::to_string(&model)?],
    )?;
    let both = space::choices(dir)?;
    assert_eq!(both.len(), 2);
    assert!(both[0].preferred && !both[1].preferred);
    assert_eq!(both[1].destination, "回环服务，可能转发");
    let id = &both[1].id;
    let answer = json!({"decision":"ok","limits":"none","evidence":"sample","next":"wait"});
    let worker = super::super::tests::reply_once(
        server,
        json!({"message":{"content":answer.to_string()}}).to_string(),
    );
    let result = explain_selected(
        dir,
        8,
        &rows(),
        Some(id),
        || true,
        |p| p.contains("127.0.0.1") && p.contains("demo:7b"),
    )?;
    assert_eq!(result.decision, "ok");
    assert!(worker.join().unwrap().contains("demo:7b"));
    assert_eq!(read(dir, Use::Default)?.revision, 1);
    assert_eq!(read(dir, Use::Explain)?.revision, 0);
    catalog(dir, Some(model))?;
    assert_eq!(
        explain_selected(dir, 8, &rows(), Some(id), || true, |_| panic!("fallback")).err(),
        Some("settings")
    );
    assert_eq!(space::choices(dir)?[0].id, only[0].id);
    Ok(())
}
#[test]
fn explicit_review_sends_exact_preview_to_one_loopback_provider() -> crate::Result<()> {
    for (protocol, space) in [
        (Protocol::Ollama, false),
        (Protocol::OpenAiCompatible, false),
        (Protocol::Ollama, true),
        (Protocol::OpenAiCompatible, true),
    ] {
        let dir = tempfile::tempdir()?;
        let server = TcpListener::bind("127.0.0.1:0")?;
        super::super::update(
            dir.path(),
            Use::Explain,
            0,
            Some(settings(&server, protocol)),
        )?;
        let preview = std::cell::RefCell::new(String::new());
        let content =
            json!({"decision":"ok","limits":"none","evidence":"sample","next":"wait"}).to_string();
        let body = if protocol == Protocol::Ollama {
            json!({"message":{"content":content}})
        } else {
            json!({"choices":[{"message":{"content":content}}]})
        };
        let worker = super::super::tests::reply_once(server, body.to_string());
        let answer = if space {
            let d = dir.path();
            crate::store::control(d)?.execute_batch(
                "INSERT INTO scans(id,status,files,bytes) VALUES(1,'complete',1,26)",
            )?;
            crate::store::inventory(d)?.execute_batch(r"INSERT INTO entries VALUES (1,'private\target\debug\secret.txt',26,26,'other',NULL);INSERT INTO checkpoint VALUES(1,1,26);")?;
            let panel = || super::super::space::panel(d, 1, r"private\target", true);
            crate::store::control(d)?
                .execute_batch("INSERT INTO baselines(id,scope) VALUES(1,x'1234')")?;
            let other = TcpListener::bind("127.0.0.1:0")?;
            super::super::update(d, Use::Explain, 1, Some(settings(&other, protocol)))?;
            let choices = panel()?.choices;
            assert_eq!(choices.len(), 2);
            let choice = &choices[1].id; // Select the catalog route, never change the override.
            assert!(panel()?.cached.is_none());
            let ask = |yes| {
                super::super::space::explain(
                    d,
                    1,
                    r"private\target",
                    true,
                    choice,
                    || true,
                    |s| {
                        *preview.borrow_mut() = s.into();
                        yes
                    },
                )
            };
            assert_eq!(ask(false).err(), Some("denied"));
            let result = ask(true)?;
            assert_eq!(ask(false).err(), Some("denied"));
            let cached = panel()?.cached.unwrap();
            assert_eq!(cached.answer.decision, "ok");
            assert_eq!(super::super::read(d, Use::Explain)?.revision, 2);
            assert!(!serde_json::to_value(&cached)?["stale"].as_bool().unwrap());
            crate::store::control(d)?.execute_batch("INSERT INTO scans(id,status,files,bytes) VALUES(2,'complete',1,27); INSERT INTO baselines(id,scope) VALUES(2,x'1234')")?;
            crate::store::inventory(d)?.execute_batch(r"INSERT INTO entries VALUES (2,'private\target\debug\secret.txt',27,27,'other',NULL);INSERT INTO checkpoint VALUES(2,1,27);")?;
            let reopened = || super::super::space::panel(d, 2, r"private\target", true);
            assert_eq!(
                serde_json::to_value(reopened()?.cached.unwrap())?["stale"],
                true
            );
            crate::store::control(d)?
                .execute_batch("UPDATE baselines SET scope=x'5678' WHERE id=2")?;
            assert!(reopened()?.cached.is_none());
            result.answer
        } else {
            explain(
                dir.path(),
                8,
                &rows(),
                || true,
                |s| {
                    *preview.borrow_mut() = s.into();
                    true
                },
            )?
        };
        assert_eq!(answer.decision, "ok");
        let sent = worker.join().unwrap();
        let (head, body) = sent.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with(if protocol == Protocol::Ollama {
            "POST /api/chat "
        } else {
            "POST /v1/chat/completions "
        }));
        assert!(!head.to_lowercase().contains("authorization:"));
        if protocol == Protocol::OpenAiCompatible {
            let payload: serde_json::Value = serde_json::from_str(body)?;
            assert_eq!(
                payload["response_format"]["json_schema"]["schema"]["required"],
                json!(["decision", "evidence", "limits", "next"])
            );
        }
        assert!(
            preview.borrow().contains(body)
                && (if space {
                    body.contains("target")
                        && body.contains("debug")
                        && !body.contains("private")
                        && !body.contains("secret.txt")
                } else {
                    body.contains("20.0%")
                })
                && !body.contains("888888")
        );
    }
    Ok(())
}

#[test]
fn refusal_revoke_and_settings_change_make_no_connection() -> crate::Result<()> {
    let dir = tempfile::tempdir()?;
    let server = TcpListener::bind("127.0.0.1:0")?;
    server.set_nonblocking(true)?;
    let p = || Some(settings(&server, Protocol::Ollama));
    super::super::update(dir.path(), Use::Explain, 0, p())?;
    let active = Cell::new(true);
    let ask = |review: fn() -> bool| explain(dir.path(), 8, &rows(), || true, |_| review()).err();
    assert_eq!(ask(|| false), Some("denied"));
    assert_eq!(
        explain(
            dir.path(),
            8,
            &rows(),
            || active.get(),
            |_| {
                active.set(false);
                true
            }
        )
        .err(),
        Some("changed")
    );
    assert_eq!(
        explain(
            dir.path(),
            8,
            &rows(),
            || true,
            |_| {
                super::super::update(dir.path(), Use::Explain, 1, p()).unwrap();
                true
            }
        )
        .err(),
        Some("changed")
    );
    assert_eq!(
        explain(dir.path(), 9, &rows(), || true, |_| panic!()).err(),
        Some("samples")
    );
    let mut protected = p().unwrap();
    protected.credential = Credential::ProtectedSlot;
    assert_ne!(
        slot(Use::Explain, 2, Some(&protected)),
        slot(Use::TicketReview, 2, Some(&protected))
    );
    assert_ne!(
        slot(Use::Explain, 2, Some(&protected)),
        slot(Use::Explain, 3, Some(&protected))
    );
    super::super::update(dir.path(), Use::Explain, 2, Some(protected))?;
    assert_eq!(ask(|| panic!()), Some("route"));
    assert_eq!(
        server.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    Ok(())
}

#[test]
#[ignore]
fn live_codex_cpu() -> crate::Result<()> {
    let dir = tempfile::tempdir()?;
    let choice = Preference {
        protocol: Protocol::Codex,
        endpoint: "codex://local".into(),
        model: "Codex (OpenAI)".into(),
        credential: Credential::Anonymous,
        timeout_seconds: 90,
    };
    crate::model_settings::update(dir.path(), Use::Explain, 0, Some(choice))?;
    let answer = explain(
        dir.path(),
        8,
        &rows(),
        || true,
        |s| s.contains("OpenAI") && s.contains("样本数 3"),
    )?;
    assert!(!answer.decision.is_empty());
    Ok(())
}

#[test]
fn fenced_reply_and_failure_reasons() {
    let ok = r#"{"decision":"工具","evidence":"名称","limits":"未知","next":"保留"}"#;
    let message = json!({"content":ok});
    let duplicate = format!(r#"{{"done":false,"done":true,"message":{message}}}"#);
    assert_eq!(
        decode(Protocol::Ollama, duplicate.as_bytes()).err(),
        Some("invalid")
    );
    let tool = json!({"choices":[{"message":{"content":ok,"tool_calls":[{}]}}]});
    assert_eq!(
        decode(Protocol::OpenAiCompatible, tool.to_string().as_bytes()).err(),
        Some("invalid")
    );
    assert!(parse_answer(&format!("```json\r\n{ok}\r\n```")).is_ok());
    assert!(parse_answer(&format!("{ok} trailing")).is_err());
    assert_eq!(parse_answer("{}").err(), Some("fields"));
    assert_eq!(parse_answer("{").err(), Some("truncated"));
    assert_eq!(
        parse_answer(&ok.replace("保留", &"x".repeat(501))).err(),
        Some("fields")
    );
    assert_eq!(
        decode(
            Protocol::OpenAiCompatible,
            br#"{"choices":[{"finish_reason":"length"}]}"#
        )
        .err(),
        Some("truncated")
    );
}

#[test]
fn offline_native_analysis_discards_bad_and_late_results_then_recovers() -> crate::Result<()> {
    use crate::{
        model_settings::{calls, open},
        tools::{
            Tool,
            harness::analysis_fixture::{self, Reply},
        },
    };
    const OK: &str = r#"{"decision":"正常","evidence":"读数","limits":"单机","next":"观察"}"#;
    for (tool, protocol, name) in [
        (Tool::Dsh, Protocol::Dsh, "DeepSeek Harness (DeepSeek)"),
        (Tool::Agy, Protocol::Agy, "Antigravity (Google)"),
    ] {
        let dir = tempfile::tempdir()?;
        let path = dir.path();
        let preference = Preference {
            protocol,
            endpoint: format!("{}://local", tool.name()),
            model: name.into(),
            timeout_seconds: 90,
            credential: Credential::Anonymous,
        };
        // Seed the isolated store without performing installation/login checks.
        open(path)?.execute(
            "INSERT INTO model_preferences VALUES('default',1,?)",
            [serde_json::to_string(&preference)?],
        )?;
        let prompt = "本机采样包含中文、换行和引号 \"。\n".repeat(1100);
        for (reply, cancel, error, expected) in [
            (Reply::Answer(OK), false, None, "success"),
            (Reply::Answer("{"), false, Some("invalid"), "format"),
            (Reply::Answer("{}"), false, Some("fields"), "format"),
            (
                Reply::Closed("invalid_grant: token expired"),
                false,
                Some("login"),
                "login",
            ),
            (
                Reply::Stderr("connect ENETUNREACH"),
                false,
                Some("offline"),
                "offline",
            ),
            (
                Reply::Closed("ECONNRESET"),
                false,
                Some("offline"),
                "offline",
            ),
            (
                Reply::Stderr("request timed out"),
                false,
                Some("timeout"),
                "timeout",
            ),
            (Reply::Deadline, false, Some("timeout"), "timeout"),
            (Reply::Answer(OK), true, Some("changed"), "interrupted"),
            (Reply::Answer(OK), false, None, "success"),
        ] {
            let active = Cell::new(true);
            let approved = Cell::new(false);
            let answer = reviewed_with(
                path,
                8,
                Subject {
                    source: Source::Home,
                    target: id("offline-fixture"),
                    facts: summary(&rows(), 8).unwrap(),
                    label: "本机 CPU",
                    question: QUESTION,
                    prompt: prompt.clone(),
                },
                || effective(path, Use::Explain),
                || active.get(),
                |preview| {
                    assert!(preview.ends_with(&prompt));
                    approved.set(true);
                    true
                },
                |selected, body, valid| {
                    assert!(approved.get() && selected == protocol);
                    assert_eq!(body, prompt);
                    analysis_fixture::invoke(tool, body, valid, || {
                        active.set(!cancel);
                        reply
                    })
                },
            );
            assert_eq!(answer.err(), error);
            let observed = calls::view(path, Use::Explain)?.last_call.unwrap();
            assert_eq!(observed.outcome, expected);
            assert!(observed.protocol == protocol);
            assert!(calls::view(path, Use::TicketReview)?.last_call.is_none());
        }
    }
    Ok(())
}

#[test]
fn connection_probe_only_sends_fixed_content_after_consent() -> crate::Result<()> {
    for protocol in [Protocol::Ollama, Protocol::OpenAiCompatible] {
        let dir = tempfile::tempdir()?;
        let server = TcpListener::bind("127.0.0.1:0")?;
        let pref = || settings(&server, protocol);
        super::super::update(dir.path(), Use::Default, 0, Some(pref()))?;
        assert_eq!(
            super::super::connection::check(
                dir.path(),
                pref(),
                Some(Use::Default),
                || true,
                |_| false
            ),
            Err("denied")
        );
        let selected = pref();
        let reply = json!({"decision":"OK","evidence":"OK","next":"OK","limits":"OK"}).to_string();
        let body = if protocol == Protocol::Ollama {
            json!({"message":{"content":reply}})
        } else {
            json!({"choices":[{"message":{"content":reply}}]})
        };
        let worker = super::super::tests::reply_once(server, body.to_string());
        super::super::connection::check(
            dir.path(),
            selected,
            Some(Use::Default),
            || true,
            |preview| preview.contains("demo:7b") && preview.contains("Return only"),
        )?;
        let payload = worker.join().unwrap();
        assert!(payload.contains("Return only"));
        assert!(!payload.contains("process_count"));
        assert_eq!(super::super::read(dir.path(), Use::Default)?.revision, 1);
    }
    Ok(())
}
