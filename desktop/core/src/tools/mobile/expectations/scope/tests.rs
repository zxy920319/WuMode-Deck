use super::*;
use std::fs;

#[test]
fn isolated_scope_review() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = &tmp.path().join("state");
    let repo = tmp.path().join("repo");
    fs::create_dir(dir)?;
    fs::create_dir_all(repo.join("models"))?;
    git(&repo, &["init", "-b", "main"])?;
    fs::write(repo.join("models/user.rs"), "pub struct Original;\n")?;
    git(&repo, &["add", "models/user.rs"])?;
    git(
        &repo,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-m",
            "fixture",
        ],
    )?;
    let base = git(&repo, &["rev-parse", "HEAD"])?;
    git(&repo, &["update-ref", "refs/remotes/origin/main", &base])?;
    let branch = "codex/scope";
    let tree = TaskTree::mobile(dir, &repo, (&base, "main"), branch, || Ok(()), || true)?;
    let path = tree.path().join("models/user.rs");
    let b = Binding {
        repo,
        remote: "https://github.com/example/disposable.git".into(),
        device: id()?,
        grant: id()?,
        allow_delivery: false,
        authorization: None,
        github: 1,
        target: "main".into(),
        project: id()?,
    };
    let native = id()?;
    let o = Offer {
        context_binding: None,
        material: None,
        transfer: None,
        request: id()?,
        ticket: id()?,
        snapshot: id()?,
        version: 1,
        sequence: 0,
        reply: None,
        token_budget: None,
        permit_project_merge: false,
        delivery: false,
        agent: "codex".into(),
    };
    let c = crate::overview::decisions::db(dir)?;
    assert!(admit(&c, &o)?);
    let info = json!({"tree":tree.checkpoint(),"branch":branch,"mergeBase":base,"agent":"codex","project":b.project,"session":native,"ticket":o.ticket,"started":1,"checkout":tree.path(),"pairing":id()?});
    drop(tree);
    c.execute(
        "UPDATE mobile_runs SET phase='paused',result=?",
        [history::seal(&o.request, &info)?],
    )?;
    let q = json!({"action":"scope_review","request":o.request});
    let policy = rules(
        &json!({"context":{"ticket":{"definition":{"goal":"仅调整显示","out_of_scope":["模型重构"]}}}}),
    );
    let report = |q: &Value, v: &str| review(dir, &c, &b, &info, q, &policy, v);
    let empty = |v: &Value| assert_eq!(v["items"], json!([]));
    let path_log = tmp.path().join("sample.jsonl");
    let at = "2026-01-02T00:01:00Z";
    let evt = |p: Value| json!({"type":"event_msg","payload":p,"timestamp":at}).to_string();
    let count = |id: &str, n: u64| {
        evt(
            json!({"type":"token_count","info":{"response_id":id,"last_token_usage":{"input_tokens":n,"output_tokens":5,"cached_input_tokens":1,"reasoning_output_tokens":0}}}),
        )
    };
    let log=[json!({"type":"session_meta","payload":{"id":native}}).to_string(),
        json!({"type":"turn_context","payload":{"turn_id":"test","model":"gpt-5"}}).to_string(),
        evt(json!({"type":"exec_command_end","command":["cargo","test","--workspace"],"cwd":"test","call_id":"test","exit_code":0})),
        count("test",1000),
        evt(json!({"type":"patch_apply_end","call_id":"patch","success":true,"changes":{(path.to_str().unwrap()):{"type":"update","unified_diff":"-pub struct Original;\n+pub struct Replacement;"}}})),
        count("edit",20)].join("\n");
    fs::write(&path_log, log)?;
    let meter = crate::meter::execute(dir, &json!({"action":"import"}), Some(&path_log))?;
    assert!(!meter.to_string().contains("Replacement"));
    assert_eq!(meter["pulse"]["all"]["total"], 1030);
    fs::write(&path, "pub struct Unrelated;\n")?;
    empty(&report(&q, "one")?);
    fs::write(&path, "pub struct Replacement;\n")?;
    let s = crate::meter::for_session(dir, meter["session"].as_str().unwrap()).unwrap();
    assert_eq!(s["rows"][1]["operations"][0]["kind"], "model_change");
    assert_eq!(s["rows"][1]["known_turn"], true);
    let pin = TaskTree::reopen_mobile(dir, &b.repo, &info["tree"], &|| true)?;
    let proofs = crate::overview::trees::model_changes(
        &b.repo,
        &pin,
        meter["session"].as_str().unwrap(),
        &base,
        branch,
        &HashSet::from([s["rows"][1]["operations"][0]["file"]
            .as_str()
            .unwrap()
            .to_owned()]),
    )
    .ok_or("no proof")?;
    assert_eq!(proofs.len(), 1);
    drop(pin);
    let found = report(&q, "one")?;
    assert_eq!(found["items"][0]["tokens"], 25);
    assert_eq!(found["clause"], "模型重构");
    let mut copy = json!({"action":"scope_feedback","request":o.request,"mode":"copy","token":found["items"][0]["token"],"target":found["items"][0]["targets"][0]["id"],"expiry":found["items"][0]["expiry"],"confirm":true});
    let mut stale = copy.clone();
    stale["expiry"] = json!(1);
    assert!(report(&stale, "one").is_err());
    assert_eq!(report(&copy, "one")?["sent"], false);
    assert!(report(&copy, "two").is_err());
    copy["mode"] = json!("expected");
    report(&copy, "one")?;
    empty(&report(&q, "one")?);
    assert!(report(&copy, "one").is_err());
    assert_eq!(report(&q, "two")?["items"][0]["tokens"], 25);
    let other = id()?;
    c.execute(
        "UPDATE mobile_runs SET result=?",
        [history::seal(&o.request, &info)?],
    )?;
    assert!(!unique(&c, &other, &info)?);
    assert!(!unique(
        &c,
        &other,
        &json!({"session":id()?,"checkout":info["checkout"]})
    )?);
    assert!(!unique(
        &c,
        &other,
        &json!({"session":native,"checkout":"different"})
    )?);
    fs::write(&path, "pub struct Original;\n")?;
    empty(&report(&q, "two")?);
    Ok(())
}
#[test]
fn excludes_weak_signals() {
    use crate::meter::structure::signature;
    assert!(signature("x", "-name: Old\n+name: New").is_none());
    assert!(signature("x", "-pub struct A;\n+pub struct A {}").is_none());
    assert!(signature("x", "+pub struct Necessary;").is_none());
    assert!(exclusion(&json!({"clauses":[{"source":"goal","text":"模型重构"},{"source":"out_of_scope","text":"允许必要的模型重构"}]})).is_none());
}
