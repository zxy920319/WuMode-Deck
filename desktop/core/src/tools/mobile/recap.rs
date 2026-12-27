//! An explicit read, using an existing Hub session. Only return references
//! and discrete delivery states. Never cache Memory or expose ticket bodies.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map_or(&[], Vec::as_slice)
}
fn sha(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn decisions(graph: &Value) -> Value {
    let lib = &graph["library"];
    if !graph["snapshot"].is_string() || !lib["Nodes"].is_array() {
        return Value::Null;
    }
    let nodes = list(lib, "Nodes")
        .iter()
        .filter(|n| n["Kind"] == "decision" && !text(n, "ID").is_empty())
        .collect::<Vec<_>>();
    let ids = nodes.iter().map(|n| text(n, "ID")).collect::<BTreeSet<_>>();
    let items=nodes.iter().take(20).map(|n|{
        let by=list(lib,"Edges").iter().filter(|e|e["Kind"]=="supersedes" && e["To"]==n["ID"] && ids.contains(text(e,"From"))).map(|e|&e["From"]).collect::<Vec<_>>();
        json!({"id":n["ID"],"title":n["Title"],"revision":n["Revision"],"updated":n["Updated"],"replacedBy":by})
    }).collect::<Vec<_>>();
    json!({"snapshot":graph["snapshot"],"items":items})
}
fn delivery(book: &Value, id: &str, repo: u64, target: &str, now: i64) -> Vec<Value> {
    let plan = &book["Plans"][id];
    if plan["Abandoned"] == true {
        return vec![];
    }
    let mut out = vec![];
    for (product, u) in plan["Units"].as_object().into_iter().flatten() {
        let t = &u["Target"];
        if t["Repository"] != repo || t["Branch"] != target || text(t, "Environment").is_empty() {
            continue;
        }
        let at = time::OffsetDateTime::parse(
            text(u, "Since"),
            &time::format_description::well_known::Rfc3339,
        )
        .ok()
        .map(|v| v.unix_timestamp());
        let stale = at.is_none_or(|v| v > now || now - v > 30 * 86400);
        let stage = text(u, "Stage");
        let kind = text(t, "Kind");
        let verified = stage == "delivered"
            && !text(u, "Evidence").trim().is_empty()
            && !stale
            && text(u, "Exception").is_empty();
        let state = match (kind, stage) {
            (_, "rollback" | "reverted") => "已回滚",
            ("service", "delivered") if verified && u["Step"].as_u64().unwrap_or(0) >= 2 => {
                "部署已验证"
            }
            (_, "delivered") if verified => "交付已验证，运行未知",
            ("desktop" | "package", "waiting" | "running")
                if u["Step"].as_u64().unwrap_or(0) > 0 =>
            {
                "已构建，运行未知"
            }
            _ => "当前运行未知",
        };
        out.push(json!({"product":product,"environment":t["Environment"],"version":u["Version"],"at":at,"stale":stale,"state":state,"stage":stage}));
    }
    out
}
fn project(overview: &Value, history: &Value, book: &Value, graph: &Value, now: i64) -> Value {
    let repo = &overview["Repository"];
    let github = repo["id"].as_u64().unwrap_or(0);
    let branch = text(repo, "branch");
    let name = text(repo, "name");
    let keys = &overview["TicketKeys"];
    let mut changes = BTreeMap::new();
    let mut add = |pr: u64, sha1: &Value, ticket: &str, at: &Value| {
        let url = format!("https://github.com/{name}/pull/{pr}");
        if pr == 0 || !sha(sha1) || !crate::overview::github_pr(&url) {
            return;
        }
        let row = changes
            .entry(pr)
            .or_insert_with(|| json!({"pr":pr,"url":url,"commit":sha1,"at":at,"tickets":[]}));
        if row["commit"] != *sha1 {
            return;
        }
        if uuid(ticket)
            && keys[ticket].is_string()
            && !list(row, "tickets").iter().any(|r| r["id"] == ticket)
        {
            let units = delivery(book, ticket, github, branch, now);
            row["tickets"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":ticket,"key":keys[ticket],"units":units}));
        }
    };
    for r in list(overview, "Recent") {
        if r["Repo"] == github
            && r["Merged"].is_string()
            && r["URL"] == format!("https://github.com/{name}/pull/{}", r["Number"])
        {
            add(
                r["Number"].as_u64().unwrap_or(0),
                &r["SHA"],
                "",
                &r["Merged"],
            );
        }
    }
    if history["project"]["id"] == overview["ID"] {
        for r in list(history, "contributions") {
            if r["repository"] == github
                && r["target"] == branch
                && keys[text(r, "ticket_id")] == r["ticket_key"]
            {
                add(
                    r["merge"]["pr"].as_u64().unwrap_or(0),
                    &r["merge"]["result"],
                    text(r, "ticket_id"),
                    &Value::Null,
                );
            }
        }
    }
    json!({"project":overview["ID"],"repo":name,"branch":branch,"checked":now,"delivery":book["Plans"].is_object(),"decisions":decisions(graph),"changes":changes.into_values().rev().take(24).collect::<Vec<_>>()})
}
pub(crate) fn read(dir: &Path, q: &Value) -> Result<Value> {
    let (b, pairing) = crate::model_settings::assistant::policy_binding(dir)?;
    if q["project"] != b.project {
        return Err("wrong project".into());
    }
    let (thread, session) = b.project_reader(&crate::store::control(dir)?, &pairing)?;
    if b.status_for(&thread, Some(&session))? != b.grant {
        return Err("grant".into());
    }
    let fetch = |action: &str, body: Value| -> Result<Value> {
        let v = b.query(&thread, action, body)?;
        if v["session_id"] != session {
            return Err("changed".into());
        }
        Ok(v["context"].clone())
    };
    let overview = fetch("overview", json!({}))?;
    if overview["ID"] != b.project
        || overview["Repository"]["id"] != b.github
        || overview["Repository"]["branch"] != b.target
    {
        return Err("binding".into());
    }
    let history = fetch("history", json!({})).unwrap_or_default();
    let book = fetch("manage", json!({"kind":"delivery_status"})).unwrap_or_default();
    let graph = client(
        &thread,
        &[
            "--device",
            &b.device,
            "--project",
            &b.project,
            "memory",
            "graph",
        ],
        json!({}),
    )
    .unwrap_or_default();
    if b.status_for(&thread, Some(&session))? != b.grant
        || crate::model_settings::assistant::policy_binding(dir)? != (b.clone(), pairing)
    {
        return Err("revoked".into());
    }
    Ok(project(
        &overview,
        &history,
        &book,
        &graph,
        time::OffsetDateTime::now_utc().unix_timestamp(),
    ))
}

#[test]
fn explicit_project_evidence_only() {
    let id = "12345678-1000-4000-8000-000000000001";
    let sha = "a".repeat(40);
    let overview = json!({"ID":"p","Repository":{"name":"demo/repo","id":9,"branch":"main"},"TicketKeys":{(id):"T-1"},"Recent":[{"Number":3,"SHA":sha,"URL":"https://github.com/demo/repo/pull/3","Repo":9,"Merged":"2026-01-01T00:00:00Z"}]});
    let history = json!({"project":{"id":"p"},"contributions":[{"repository":9,"ticket_id":id,"ticket_key":"T-1","target":"main","merge":{"result":sha,"pr":1}}]});
    let graph = json!({"snapshot":"s","library":{"Nodes":[{"ID":"old","Kind":"decision"},{"ID":"new","Kind":"decision"},{"ID":"hidden","Title":"PRIVATE"}],"Edges":[{"From":"new","To":"old","Kind":"supersedes"}]}});
    let unit = |repo, kind: &str, step, stage: &str| json!({"Target":{"Repository":repo,"Branch":"main","Environment":"prod","Kind":kind},"Step":step,"Stage":stage,"Since":"2026-01-01T00:00:00Z","Evidence":"PRIVATE"});
    let book = json!({"Plans":{(id):{"Units":{"a":unit(9,"service",2,"delivered"),"b":unit(9,"desktop",1,"waiting"),"c":unit(9,"service",0,"rollback"),"hidden":unit(8,"service",2,"delivered")}}}});
    let v = project(&overview, &history, &book, &graph, 1767225601);
    assert_eq!(v["decisions"]["items"][0]["replacedBy"][0], "new");
    assert_eq!(v["changes"][0]["tickets"], json!([]));
    let units = &v["changes"][1]["tickets"][0]["units"];
    assert_eq!(units.as_array().unwrap().len(), 3);
    assert_eq!(units[0]["state"], "部署已验证");
    assert_eq!(units[1]["state"], "已构建，运行未知");
    assert_eq!(units[2]["state"], "已回滚");
    assert!(!v.to_string().contains("PRIVATE"));
    assert!(
        !project(&overview, &history, &book, &Value::Null, 1800000000)
            .to_string()
            .contains("部署已验证")
    );
    let plain = project(&overview, &history, &Value::Null, &Value::Null, 0);
    assert!(plain["decisions"].is_null());
    assert_eq!(plain["changes"][1]["tickets"][0]["units"], json!([]));
}

#[test]
#[ignore = "explicitly supplied, redacted project evidence only"]
fn selected_project_history() -> Result<()> {
    let sample: Value = serde_json::from_str(&std::env::var("DECK_SELECTED_PROJECT_FACTS")?)?;
    let result = project(
        &sample["overview"],
        &sample["history"],
        &Value::Null,
        &Value::Null,
        0,
    );
    let change = &result["changes"][0];
    assert!(
        change["pr"] == sample["pr"]
            && change["commit"] == sample["result"]
            && change["tickets"][0]["id"] == sample["ticket"]
    );
    assert!(change["tickets"][0]["units"] == json!([]));
    Ok(())
}
