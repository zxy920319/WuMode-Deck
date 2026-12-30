use super::*;

fn metered() -> Value {
    usage(br#"{"type":"item.completed","item":{"text":"not retained"}}
{"type":"turn.completed","model":"gpt-5.3-codex","usage":{"input_tokens":800,"cached_input_tokens":600,"output_tokens":200,"reasoning_output_tokens":30}}"#)
}
#[test]
fn native_count_ignores_non_native_and_invalid_evidence() {
    assert_eq!(metered()["total"], 1000);
    for line in [
        r#"{"type":"turn.completed","usage":{"input_tokens":1,"cached_input_tokens":2,"output_tokens":1}}"#,
        r#"{"type":"turn.completed","usage":{"input_tokens":1,"output_tokens":1,"total_tokens":99}}"#,
        r#"{"type":"item.completed","usage":{"input_tokens":1,"output_tokens":1}}"#,
        r#"{"type":"turn.completed","usage":{"input_tokens":1,"input_tokens":1,"output_tokens":1}}"#,
        r#"{"type":"turn.completed","usage":{"input_tokens":1}}"#,
    ] {
        assert!(usage(line.as_bytes()).is_null());
    }
    assert_eq!(
        usage(br#"{"type":"turn.completed","usage":{"input_tokens":0,"output_tokens":0}}"#)["total"],
        0
    );
}

#[test]
fn partial_measurement_and_exact_price_are_separate() -> Result<()> {
    let mut totals = Totals::default();
    let mut p = Policy {
        tokens: 7500,
        cents: 0,
        pause: true,
        price: Some(Rate {
            model: "gpt-5.3-codex".into(),
            input: 10_000_000,
            cached: 1_000_000,
            output: 20_000_000,
        }),
    };
    for i in 0..10 {
        let mut info = json!({});
        start(&mut info, "round1")?;
        assert!(start(&mut info, "round1").is_err());
        if i < 6 {
            info["budgetTurns"]["round1"]["usage"] = metered();
        }
        totals.add(&info, &p)?;
    }
    assert_eq!((totals.runs, totals.metered, totals.tokens), (10, 6, 6000));
    assert_eq!(totals.cost, 39_600_000_000);
    assert_eq!(totals.level(&p, 0), ("incomplete", true));
    p.tokens = 0;
    p.cents = 3;
    assert_eq!(totals.level(&p, 0), ("reached", true));
    p.pause = false;
    assert_eq!(totals.level(&p, 0), ("reached", false));
    let mut other = Totals::default();
    let info = json!({"budgetTurns":{"a":{"usage":metered()}}});
    p.price.as_mut().unwrap().model = "different".into();
    other.add(&info, &p)?;
    p.price = None;
    other.add(&info, &p)?;
    assert_eq!(other.priced, 0);
    assert_eq!(other.level(&p, 0), ("incomplete", false));
    Ok(())
}

#[test]
fn sealed_policies_dedupe_replay_and_resume_after_top_up() -> Result<()> {
    let c = Connection::open_in_memory()?;
    db(&c)?;
    c.execute_batch(
        "CREATE TABLE mobile_runs(request TEXT PRIMARY KEY,ticket TEXT,execution TEXT,result BLOB)",
    )?;
    let binding = json!({"project":"p","device":"d","repo":"path","remote":"https://github.com/test/repo.git","target":"main","github":11,"grant":"grant"});
    let b: Binding = serde_json::from_value(binding.clone())?;
    let mut info = json!({"binding":binding,"key":"WI-DEMO","ticket":"task","project":"p","execution":"run","budgetTurns":{"a":{"at":100,"usage":metered()}}});
    c.execute(
        "INSERT INTO mobile_runs VALUES ('request','task','run',?)",
        [history::seal("request", &info)?],
    )?;
    let first = view(&c, &b, &json!({}))?;
    assert_eq!(first["items"].as_array().unwrap().len(), 3);
    for i in 0..3 {
        let key = &first["items"][i]["scope"];
        let mut edit = json!({"action":"save_budget","scope":key,"policy":{"tokens":1250,"pause":true},"version":0});
        let read = view(&c, &b, &edit)?;
        assert_eq!(read["items"][i]["status"], "near");
        assert!(view(&c, &b, &edit).is_err());
        for _ in 0..3 {
            assert_eq!(check(&c, "request", &info)?, ("near", false));
        }
        edit["version"] = json!(1);
        edit["policy"]["tokens"] = json!(1000);
        view(&c, &b, &edit)?;
        assert_eq!(check(&c, "request", &info)?, ("reached", true));
        edit["version"] = json!(2);
        edit["policy"]["tokens"] = json!(2000);
        view(&c, &b, &edit)?;
        assert_eq!(check(&c, "request", &info)?, ("normal", false));
    }
    let preview = view(&c, &b, &json!({"action":"preview_delegations"}))?;
    let limits = preview["request"]["rules"].as_array().unwrap();
    assert_eq!(limits.len(), 3);
    assert!(
        limits
            .iter()
            .all(|l| l["limit"] == 2000 && l.get("price").is_none())
    );
    assert!(preview.get("other").is_none());
    let mut changed = b.clone();
    changed.project = "other".into();
    assert_eq!(
        view(&c, &changed, &json!({"action":"preview_delegations"}))?,
        json!({})
    );
    info["tokenBudget"] = json!(1000);
    assert_eq!(check(&c, "request", &info)?, ("reached", true));
    info["tokenBudget"] = json!(2000);
    assert_eq!(check(&c, "request", &info)?, ("normal", false));
    info["quota_limited_at"] = json!(1590);
    info["estimated_recovery_at"] = json!(1600);
    assert_eq!(check(&c, "request", &info)?, ("normal", false));
    let mut other = binding.clone();
    other["grant"] = json!("changed");
    let empty = view(&c, &serde_json::from_value(other)?, &json!({}))?;
    assert_eq!(empty["items"].as_array().unwrap().len(), 1);
    assert!(empty["items"][0]["tokens"].is_null());
    Ok(())
}

#[test]
fn missing_receipt_is_not_zero_and_remote_pause_cannot_be_disabled_locally() -> Result<()> {
    let c = Connection::open_in_memory()?;
    let mut run = json!({
        "binding":{"project":"demo","device":"desktop","grant":"one","github":7},
        "ticket":"test","tokenBudget":2000
    });
    let before = run.clone();
    assert_eq!(check(&c, "demo", &run)?, ("normal", false));
    assert_eq!(run, before);
    start(&mut run, "review")?;
    assert_eq!(check(&c, "demo", &run)?, ("incomplete", true));
    run["budgetTurns"]["review"]["usage"] = metered();
    assert_eq!(check(&c, "demo", &run)?, ("normal", false));
    start(&mut run, "execution")?;
    assert_eq!(check(&c, "demo", &run)?, ("incomplete", true));
    let scope = keys(&run["binding"], &run["ticket"], "demo");
    let advisory = Policy {
        tokens: 1000,
        pause: false,
        ..Default::default()
    };
    save(&c, &scope[2], 0, &advisory)?;
    assert_eq!(check(&c, "demo", &run)?, ("reached", true));
    run["tokenBudget"] = json!(0);
    assert_eq!(check(&c, "demo", &run)?, ("reached", false));
    run["tokenBudget"] = json!(2000);
    run["budgetTurns"]["execution"]["usage"] = metered();
    assert_eq!(check(&c, "demo", &run)?, ("reached", true));
    Ok(())
}
