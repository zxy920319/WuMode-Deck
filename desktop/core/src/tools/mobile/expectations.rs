//! Suggestions only. Re-open the exact sealed dispatch on every read and edit.
//! Neither documents nor user instructions are persisted here.
use super::*;
mod scope;
use rusqlite::{Connection, OptionalExtension, params};

const OPTIONS: [(&str, &[&str]); 4] = [
    ("test", &["full", "local"]),
    ("retry", &["two", "three", "manual"]),
    ("scope", &["ask", "strict"]),
    ("parallel", &["independent", "review"]),
];
fn digest(v: Value) -> String {
    format!("{:x}", sha2::Sha256::digest(v.to_string()))
}
fn rules(v: &Value) -> Value {
    let c = &v["context"];
    let d = &c["ticket"]["definition"];
    let mut clauses = Vec::new();
    for kind in ["goal", "scope", "out_of_scope", "acceptance"] {
        let lines = match d[kind].as_array() {
            Some(a) => a.clone(),
            None => vec![d[kind].clone()],
        };
        for line in lines {
            if let Some(t) = line.as_str().or_else(|| line["text"].as_str()) {
                clauses.push(json!({"source":kind,"revision":v["row_version"],"text":t}));
            }
        }
    }
    for doc in std::iter::once(&c["instruction"]).chain(c["specs"].as_array().into_iter().flatten())
    {
        for line in doc["body"].as_str().unwrap_or("").lines() {
            if [
                "必须", "不得", "禁止", "测试", "验收", "授权", "回归", "范围", "并行", "重试",
                "test", "must", "required", "scope",
            ]
            .iter()
            .any(|w| line.to_lowercase().contains(w))
            {
                clauses.push(json!({"source":doc["kind"],"id":doc["id"],"revision":doc["revision"],"text":line}));
            }
        }
    }
    let full = clauses.iter().any(|r| {
        let s = r["text"].as_str().unwrap_or("").to_lowercase();
        [
            "必须全测",
            "要求全测",
            "每次全测",
            "必须运行全套",
            "必须执行全量",
            "必须全量",
            "全量测试为必需",
            "完整回归是必需",
            "must run all tests",
            "full suite required",
        ]
        .iter()
        .any(|p| s.contains(p))
    });
    let local = !full
        && clauses.iter().any(|r| {
            let s = r["text"].as_str().unwrap_or("");
            s.contains("允许局部验证") || s.contains("可先运行相关测试")
        });
    json!({"clauses":clauses,"full":full,"allowsLocal":local})
}

fn preferences(
    c: &Connection,
    keys: &[String; 3],
    snapshot: &str,
    policy: &Value,
    q: &Value,
) -> Result<Value> {
    c.execute_batch("CREATE TABLE IF NOT EXISTS workspace_expectations(scope TEXT PRIMARY KEY, rev INTEGER NOT NULL, choices TEXT NOT NULL)")?;
    let mut levels = vec![];
    let mut effective = json!({});
    let mut saved = false;
    for (level, key) in ["project", "ticket", "session"].iter().zip(keys) {
        let (mut rev, raw) = c
            .query_row(
                "SELECT rev,choices FROM workspace_expectations WHERE scope=?",
                [key],
                |r| Ok((r.get::<_, u64>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?
            .unwrap_or((0, "{}".into()));
        let mut choices: Value = serde_json::from_str(&raw)?;
        if q["action"] == "set_expectations" && q["level"] == *level {
            if q["snapshot"] != snapshot || q["revision"] != rev || q["confirm"] != true {
                return Err("stale".into());
            }
            let edit = q["choices"].as_object().ok_or("invalid")?;
            for (k, v) in edit {
                if !OPTIONS
                    .iter()
                    .any(|(name, values)| k == name && values.contains(&v.as_str().unwrap_or("")))
                {
                    return Err("invalid choice".into());
                }
            }
            choices = q["choices"].clone();
            let changed = c.execute(
                "INSERT INTO workspace_expectations(scope,rev,choices) VALUES(?1,1,?2)
              ON CONFLICT(scope) DO UPDATE SET rev=rev+1, choices=?2 WHERE rev=?3",
                params![key, choices.to_string(), rev],
            )?;
            if changed != 1 {
                return Err("conflict".into());
            }
            saved = true;
            rev += 1;
        }
        for (k, _) in OPTIONS {
            if choices[k].is_string() {
                effective[k] = json!({"value":choices[k],"source":level,"revision":rev});
            }
        }
        levels.push(json!({"level":level,"revision":rev,"choices":choices}));
    }
    if q["action"] == "set_expectations" && !saved {
        return Err("scope".into());
    }
    let conflict = policy["full"] == true && effective["test"]["value"] == "local";
    if policy["full"] == true {
        effective["test"] = json!({"value":"full","source":"required","revision":snapshot});
    }
    Ok(
        json!({"snapshot":snapshot,"levels":levels,"effective":effective,"conflict":conflict,"rules":policy,"sent":false}),
    )
}

pub(crate) fn execute(dir: &Path, q: &Value) -> Result<Value> {
    let request = field(q, "request")?;
    if !uuid(request) {
        return Err("request".into());
    }
    let (b, pairing) = crate::model_settings::assistant::policy_binding(dir)?;
    let scope_review = matches!(
        q["action"].as_str(),
        Some("scope_review" | "scope_feedback")
    );
    let mut c = if scope_review {
        crate::overview::decisions::db(dir)?
    } else {
        crate::store::control(dir)?
    };
    let (blob, ticket, snapshot, execution, turn): (Vec<u8>, String, String, String, u64) = c
        .query_row(
            "SELECT result,ticket,snapshot,execution,turn FROM mobile_runs WHERE request=?",
            [request],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
    let info = history::read(request, &blob)?;
    if info["binding"] != serde_json::to_value(&b)?
        || info["pairing"] != pairing
        || info["ticket"] != ticket
        || info["execution"] != execution
        || q["execution"] != execution
        || q["turn"] != turn
    {
        return Err("stale".into());
    }
    let client = field(&info, "client")?;
    let session = field(&info, "hub_session")?;
    if !uuid(client) || !uuid(session) || b.status_for(client, Some(session))? != b.grant {
        return Err("grant".into());
    }
    let v = b.query(client, "context", json!({"ticket_id":ticket}))?;
    Offer::check_target(&b, &v, &ticket, &snapshot, Some(&execution), None)?;
    if v["session_id"] != session
        || crate::model_settings::assistant::policy_binding(dir)? != (b.clone(), pairing.clone())
    {
        return Err("session changed".into());
    }
    let project = digest(json!([b.device, b.grant, b.project, pairing]));
    let keys = [
        project.clone(),
        digest(json!([project, ticket])),
        digest(json!([project, ticket, execution, session])),
    ];
    let tx = c.transaction()?;
    let live:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM mobile_runs WHERE request=? AND snapshot=? AND execution=? AND turn=? AND result=?)",params![request,snapshot,execution,turn,blob],|r|r.get(0))?;
    if !live {
        return Err("changed".into());
    }
    let policy = rules(&v);
    let version = digest(json!([snapshot, execution, turn, policy]));
    let out = if scope_review {
        let version = digest(json!([project, ticket, request, version, v["row_version"]]));
        let response = scope::review(dir, &tx, &b, &info, q, &policy, &version)?;
        if crate::model_settings::assistant::policy_binding(dir)? != (b, pairing) {
            return Err("authorization changed".into());
        }
        response
    } else {
        preferences(&tx, &keys, &version, &policy, q)?
    };
    tx.commit()?;
    Ok(out)
}

#[test]
fn scoped_inheritance_conflicts_and_revocation() -> Result<()> {
    let c = Connection::open_in_memory()?;
    let keys = ["p".into(), "a".into(), "s".into()];
    let rules = rules(
        &json!({"context":{"instruction":{"body":"必须全量测试","revision":3,"kind":"instruction"}}}),
    );
    let read = json!({"action":"expectations"});
    let set = |level: &str, rev: u64, choices: Value| json!({"action":"set_expectations","level":level,"snapshot":"1","revision":rev,"confirm":true,"choices":choices});
    let save = set("project", 0, json!({"test":"local","retry":"two"}));
    let out = preferences(&c, &keys, "1", &rules, &save)?;
    assert_eq!(out["conflict"], true);
    assert_eq!(out["effective"]["test"]["value"], "full");
    assert!(preferences(&c, &keys, "1", &rules, &save).is_err());
    preferences(
        &c,
        &keys,
        "1",
        &rules,
        &set("ticket", 0, json!({"retry":"three"})),
    )?;
    preferences(
        &c,
        &keys,
        "1",
        &rules,
        &set("session", 0, json!({"retry":"manual"})),
    )?;
    for (a, s, expected) in [("a", "s", "manual"), ("a", "t", "three"), ("b", "u", "two")] {
        let view = preferences(&c, &["p".into(), a.into(), s.into()], "2", &rules, &read)?;
        assert_eq!(view["effective"]["retry"]["value"], expected);
    }
    assert!(preferences(&c, &keys, "2", &rules, &set("session", 1, json!({}))).is_err());
    let cleared = preferences(&c, &keys, "1", &rules, &set("session", 1, json!({})))?;
    assert_eq!(cleared["effective"]["retry"]["value"], "three");
    assert_eq!(cleared["sent"], false);
    assert!(
        execute(
            tempfile::tempdir()?.path(),
            &json!({"request":"12345678-1000-4000-8000-000000000001"})
        )
        .is_err()
    );
    Ok(())
}
