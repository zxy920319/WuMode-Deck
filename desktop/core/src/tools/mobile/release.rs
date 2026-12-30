//! An owner template can request a release. Only an independently enabled
//! workstation may dispatch it, after batch approval and merge verification.
use super::*;

const FILE: &str = "wumode-release.yml";
const RESERVED: &str = "Deck • dispatch reserved";

fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && !s.contains("..")
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}

fn steps(kind: &str) -> Result<&'static [&'static str]> {
    Ok(match kind {
        "service" => &["deploy", "verify"],
        "install" => &["install", "verify"],
        "desktop" => &["build", "verify"],
        "package" => &["build", "publish", "verify"],
        "site" => &["publish", "verify"],
        _ => return Err("unsupported release".into()),
    })
}

fn permitted(b: &Binding, product: &str, env: &str, kind: &str) -> Result<bool> {
    if !uuid(&b.project) {
        return Ok(false);
    }
    let path = profile()?
        .join(".wumode")
        .join(format!("release-{}.json", b.project));
    if !path.try_exists()? || path.metadata()?.len() > 4096 {
        return Ok(false);
    }
    let raw = std::fs::read(path)?;
    crate::unique::check(&raw)?;
    let policy: Value = serde_json::from_slice(&raw)?;
    Ok(policy
        == json!({"repository":b.github,"device":b.device,"branch":b.target,
        "product":product,"environment":env,"kind":kind,"workflow":FILE}))
}

pub(super) fn advance(
    b: &Binding,
    o: &Offer,
    packet: &Value,
    merge: &str,
    book: &Value,
    call: &impl Fn(&str, Value) -> Result<Value>,
    gh: &impl Fn(&str, Option<Value>) -> Result<Value>,
) -> Result<Option<bool>> {
    advance_with(b, o, packet, merge, book, call, gh, permitted)
}

#[allow(clippy::too_many_arguments)]
fn advance_with(
    b: &Binding,
    o: &Offer,
    packet: &Value,
    merge: &str,
    book: &Value,
    call: &impl Fn(&str, Value) -> Result<Value>,
    gh: &impl Fn(&str, Option<Value>) -> Result<Value>,
    permitted: impl Fn(&Binding, &str, &str, &str) -> Result<bool>,
) -> Result<Option<bool>> {
    let mut enabled = book["Templates"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, t)| t["DeckRelease"] == true);
    let Some((product, target)) = enabled.next() else {
        return Ok(None);
    };
    let kind = field(target, "Kind")?;
    let env = field(target, "Environment")?;
    let version = target["ReleaseVersion"]
        .as_str()
        .filter(|v| !v.is_empty())
        .unwrap_or(merge);
    let allowed = steps(kind)?;
    if enabled.next().is_some()
        || !identifier(env)
        || !identifier(version)
        || target["Repository"].as_i64().unwrap_or_default() != 0
        || merge.len() != 40
        || !merge.bytes().all(|x| x.is_ascii_hexdigit())
    {
        return Err("invalid template".into());
    }
    let repo = b
        .remote
        .strip_prefix("https://github.com/")
        .and_then(|r| r.strip_suffix(".git"))
        .ok_or("repository")?;
    let plan = &book["Plans"][&o.ticket];
    let write = |rev: &Value, task: Value| -> Result<Value> {
        let r = call(
            "manage",
            json!({"kind":"delivery","request_id":id()?,"row_version":rev,"task":task}),
        )?;
        if r["state"] != "delivery"
            || r["row_version"].as_i64() != rev.as_i64().and_then(|n| n.checked_add(1))
        {
            return Err("unconfirmed delivery write".into());
        }
        Ok(r["row_version"].clone())
    };
    let rev = &book["Revision"];
    let commits = json!([packet["head"], merge]);
    let prs = json!([packet["url"]]);
    let tickets = json!([o.ticket]);
    if plan.is_null()
        || (plan["Git"] == "unknown" && plan["Reason"] == "" && plan["Units"].is_null())
    {
        write(
            rev,
            json!({"Action":"plan","Version":version,"Tickets":tickets,"Targets":{(product):{}},
            "Reason":"Deck · 已核验合并，须在 Hub 授权批次并在本机允许工作流","Commits":commits,"PRs":prs}),
        )?;
        return Ok(Some(false));
    }
    let unit = &plan["Units"][product];
    if plan["Units"].as_object().map(|m| m.len()) != Some(1)
        || plan["Abandoned"] != false
        || unit["Target"] != *target
        || unit["Version"] != version
        || plan["PRs"] != prs
        || plan["Commits"] != commits
        || unit["Exception"] != ""
        || unit["Exceptions"]
            .as_object()
            .is_some_and(|m| !m.is_empty())
    {
        return Err("release plan changed".into());
    }
    let stage = field(unit, "Stage")?;
    let scope = format!(
        "{repo} · PR #{} · {merge} · {FILE} · {}",
        packet["pr"],
        allowed.join(" → ")
    );
    if unit["Release"] == "" && stage == "waiting" && unit["Step"] == 0 {
        write(
            rev,
            json!({"Action":"request","Release":id()?,"Product":product,"Version":version,
            "Tickets":tickets,"Scope":scope,"Commits":commits,"PRs":prs}),
        )?;
        return Ok(Some(false));
    }
    let release = field(unit, "Release")?;
    let batch = &book["Releases"][release];
    if !uuid(release)
        || batch["Decision"] != "approved"
        || batch["Tickets"] != tickets
        || batch["Product"] != *product
        || batch["Target"] != *target
        || batch["Version"] != version
        || batch["Scope"] != scope
        || !matches!(stage, "approved" | "running" | "waiting" | "delivered")
    {
        return Ok(Some(false));
    }
    if stage == "delivered" {
        return Ok(Some(
            batch["Included"] == tickets && unit["Step"] == allowed.len(),
        ));
    }
    let step = unit["Step"].as_u64().ok_or("step")? as usize;
    let action = allowed.get(step).ok_or("step")?;
    let result = |rev: &Value, stage: &str, evidence: &str, reason: &str, next: &str| {
        write(
            rev,
            json!({"Action":"result","Release":release,"Stage":stage,"Scope":action,
            "Product":product,"Version":version,"Environment":env,"Included":tickets,
            "Evidence":evidence,"Reason":reason,"Next":next,"Handler":"Deck"}),
        )
    };
    let url = format!("https://github.com/{repo}/actions/runs/");
    if stage == "approved" && step == 0 {
        if !permitted(b, product, env, kind)? {
            return Ok(Some(false));
        }
        let head = gh(&format!("repos/{repo}/commits/{}", b.target), None)?;
        if head["sha"] != merge {
            result(
                rev,
                "failed",
                merge,
                "目标分支已变化，未派发",
                "核对合并版本",
            )?;
            return Ok(Some(false));
        }
        // Persist intent before the only side effect. Compare-and-swap on the
        // ledger revision admits one sender even across overlapping idle polls.
        let locked = result(
            rev,
            "running",
            RESERVED,
            "正在申请工作流执行号",
            "回读执行号",
        )?;
        let after = call("manage", json!({"kind":"delivery_status"}))?;
        let latest = &after["context"];
        if latest["Revision"] != locked
            || latest["Templates"][product] != *target
            || latest["Releases"][release]["Decision"] != "approved"
            || latest["Plans"][&o.ticket]["Units"][product]["Evidence"] != RESERVED
            || !permitted(b, product, env, kind)?
        {
            return Ok(Some(false));
        }
        let receipt = gh(
            &format!("repos/{repo}/actions/workflows/{FILE}/dispatches"),
            Some(
                json!({"ref":b.target,"inputs":{"release":release,"version":version,"environment":env,
                "commit":merge,"kind":kind}}),
            ),
        );
        if let Some(run) = receipt
            .ok()
            .and_then(|v| v["workflow_run_id"].as_u64())
            .filter(|n| *n > 0)
        {
            result(
                &locked,
                "running",
                &format!("{url}{run}"),
                "工作流已受理",
                "等待版本与功能验证",
            )?;
        } else {
            result(
                &locked,
                "unknown",
                RESERVED,
                "未取得工作流回执，禁止自动重发",
                "按批次号对账",
            )?;
        }
        return Ok(Some(false));
    }
    let evidence = field(unit, "Evidence")?;
    if evidence == RESERVED {
        result(
            rev,
            "unknown",
            RESERVED,
            "派发中断，禁止自动重发",
            "按批次号对账",
        )?;
        return Ok(Some(false));
    }
    let run = evidence
        .split_whitespace()
        .next()
        .and_then(|s| s.strip_prefix(&url))
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or("run missing")?;
    let path = format!("repos/{repo}/actions/runs/{run}");
    let status = gh(&path, None)?;
    let expected = format!("WuMode {release}");
    if status["id"] != run
        || status["repository"]["id"] != b.github
        || status["head_sha"] != merge
        || status["event"] != "workflow_dispatch"
        || status["display_title"] != expected
        || status["path"] != format!(".github/workflows/{FILE}")
        || status["run_attempt"] != 1
    {
        result(
            rev,
            "unknown",
            &format!("{url}{run}"),
            "批次、尝试次数或提交不符",
            "人工核对工作流",
        )?;
        return Ok(Some(false));
    }
    if status["status"] != "completed" {
        return Ok(Some(false));
    }
    let jobs = gh(&format!("{path}/attempts/1/jobs?per_page=100"), None)?;
    let marker = format!("WuMode verified {env} {version} {merge}");
    let rollback = format!("WuMode restored {env} {release}");
    let passed = |name: &str| {
        jobs["jobs"].as_array().is_some_and(|rows| {
            rows.iter().any(|j| {
                j["run_id"] == run
                    && j["steps"].as_array().is_some_and(|steps| {
                        steps
                            .iter()
                            .any(|s| s["name"] == name && s["conclusion"] == "success")
                    })
            })
        })
    };
    if status["conclusion"] != "success" || passed(&rollback) {
        let why = if passed(&rollback) {
            "工作流已验证回滚"
        } else {
            "工作流失败，需核对回滚结果"
        };
        result(
            rev,
            "failed",
            &format!("{url}{run}"),
            why,
            "核查环境后重新申请授权",
        )?;
    } else if !passed(&marker)
        || !allowed[..allowed.len() - 1]
            .iter()
            .all(|s| passed(&format!("WuMode {s}")))
    {
        result(
            rev,
            "unknown",
            &format!("{url}{run}"),
            "缺少交付阶段、版本或功能探测证据",
            "核对实际版本",
        )?;
    } else {
        result(rev, "passed", &format!("{url}{run} {marker}"), "", "")?;
    }
    Ok(Some(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    #[test]
    fn release_is_bound_to_approval_commit_run_and_runtime_probe() -> Result<()> {
        let b = Binding {
            project: id()?,
            device: id()?,
            repo: PathBuf::new(),
            remote: "https://github.com/acme/demo.git".into(),
            target: "main".into(),
            github: 11,
            grant: id()?,
            allow_delivery: true,
            authorization: None,
        };
        let o: Offer = serde_json::from_value(
            json!({"ticket":id()?,"snapshot":id()?,"request":id()?,"agent":"codex","version":3,"delivery":true}),
        )?;
        let sha = "a".repeat(40);
        let release = id()?;
        let packet = json!({"url":"https://github.com/acme/demo/pull/42","head":"feature","pr":42});
        let target =
            json!({"DeckRelease":true,"Kind":"service","Environment":"test","ReleaseVersion":"v1"});
        let mut book = json!({"Revision":3,"Templates":{"App":target}});
        let writes = RefCell::new(Vec::new());
        let latest = RefCell::new(Value::Null);
        let call = |op: &str, data: Value| -> Result<Value> {
            assert_eq!(op, "manage");
            if data["kind"] == "delivery_status" {
                return Ok(json!({"context":latest.borrow().clone()}));
            }
            writes.borrow_mut().push(data["task"].clone());
            Ok(json!({"state":"delivery","row_version":data["row_version"].as_i64().unwrap()+1}))
        };
        let starts = Cell::new(0);
        let probe = Cell::new(false);
        let rollback = Cell::new(false);
        let github = |path: &str, input: Option<Value>| -> Result<Value> {
            if path.ends_with("commits/main") {
                return Ok(json!({"sha":sha}));
            }
            if path.ends_with("dispatches") {
                assert_eq!(input.unwrap()["inputs"]["release"], release);
                starts.set(starts.get() + 1);
                return Ok(json!({"workflow_run_id":72}));
            }
            if path.ends_with("runs/72") {
                return Ok(
                    json!({"id":72,"repository":{"id":11},"head_sha":sha,"event":"workflow_dispatch","display_title":format!("WuMode {release}"),
                    "path":".github/workflows/wumode-release.yml","run_attempt":1,"status":"completed","conclusion":"success"}),
                );
            }
            assert!(path.contains("attempts/1/jobs"));
            Ok(
                json!({"jobs":[{"run_id":72,"steps":[{"name":"WuMode deploy","conclusion":"success"},
                {"name":format!("WuMode verified test {} {sha}",if probe.get(){"v1"}else{"old"}),"conclusion":"success"},
                {"name":format!("WuMode restored test {release}"),"conclusion":if rollback.get(){"success"}else{"skipped"}}]}]}),
            )
        };
        let tick = |book: &Value, allow| {
            advance_with(&b, &o, &packet, &sha, book, &call, &github, |_, _, _, _| {
                Ok(allow)
            })
        };
        assert_eq!(tick(&json!({}), true)?, None);
        tick(&book, true)?;
        let plan = writes.borrow_mut().pop().unwrap();
        assert_eq!(plan["Action"], "plan");
        book["Plans"][&o.ticket] = json!({"Units":{"App":{"Version":"v1","Target":target,"Step":0,"Stage":"waiting","Release":"","Exception":""}},
            "Abandoned":false,"Commits":plan["Commits"],"PRs":plan["PRs"]});
        tick(&book, true)?;
        let mut batch = writes.borrow_mut().pop().unwrap();
        batch["Target"] = target;
        batch["Decision"] = json!("paused");
        book["Releases"][&release] = batch;
        book["Plans"][&o.ticket]["Units"]["App"]["Release"] = json!(release);
        book["Plans"][&o.ticket]["Units"]["App"]["Stage"] = json!("approved");
        tick(&book, true)?;
        book["Releases"][&release]["Decision"] = json!("approved");
        tick(&book, false)?;
        assert!(writes.borrow().is_empty());
        let mut locked = book.clone();
        locked["Revision"] = json!(4);
        locked["Plans"][&o.ticket]["Units"]["App"]["Evidence"] = json!(RESERVED);
        locked["Plans"][&o.ticket]["Units"]["App"]["Stage"] = json!("running");
        latest.replace(locked.clone());
        tick(&book, true)?;
        assert_eq!(starts.get(), 1);
        let accepted = writes.borrow_mut().pop().unwrap();
        tick(&locked, true)?;
        assert_eq!(writes.borrow().last().unwrap()["Stage"], "unknown");
        locked["Plans"][&o.ticket]["Units"]["App"]["Evidence"] = accepted["Evidence"].clone();
        tick(&locked, true)?;
        assert_eq!(writes.borrow().last().unwrap()["Stage"], "unknown");
        probe.set(true);
        tick(&locked, true)?;
        assert_eq!(writes.borrow().last().unwrap()["Scope"], "deploy");
        locked["Plans"][&o.ticket]["Units"]["App"]["Step"] = json!(1);
        tick(&locked, true)?;
        assert_eq!(writes.borrow().last().unwrap()["Stage"], "passed");
        assert_eq!(writes.borrow().last().unwrap()["Scope"], "verify");
        rollback.set(true);
        tick(&locked, true)?;
        assert_eq!(writes.borrow().last().unwrap()["Stage"], "failed");
        assert_eq!(starts.get(), 1);
        locked["Plans"][&o.ticket]["Units"]["App"]["Stage"] = json!("delivered");
        locked["Plans"][&o.ticket]["Units"]["App"]["Step"] = json!(2);
        assert_eq!(tick(&locked, true)?, Some(false));
        locked["Releases"][&release]["Included"] = json!([o.ticket]);
        assert_eq!(tick(&locked, true)?, Some(true));
        Ok(())
    }
}
