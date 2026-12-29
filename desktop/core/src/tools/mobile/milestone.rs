//! A milestone is a Hub-owned scope, never a choice made by the model.
//! A child publishes its branch and hands off evidence. Only the coordinator
//! may integrate it, validate the goal and deliver the shared candidate.
use super::*;

pub(super) const INSTRUCTIONS: &str = r#"
本票属于里程碑。本机负责提交、推送任务分支并交接成果，不逐票开 PR。不得自行操作 Git 交付或工单。只按本票逐项验收，全部通过才返回 done。JSON 还必须包含 passed:true、全部改动相对路径 files 数组、evidence（键为各验收 ID，值为具体证据）、unit_tests（status 为 passed、command 为实际单测命令、evidence 为脱敏的实测结果）。整体验证由负责人集中执行，不填写 goal.*。"#;

fn sha(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()) && s.bytes().any(|b| b != b'0')
    })
}

pub(super) fn allowed(c: &Value, default: &str) -> bool {
    let target = &c["ticket"]["target_branch"];
    let inherited = &c["inherited_target"];
    let in_scope = c["milestone"].is_object();
    let branch = if in_scope {
        inherited.as_str().or(target.as_str()).unwrap_or_default()
    } else {
        default
    };
    if !in_scope {
        if !c["milestone"].is_null()
            || !inherited.is_null()
            || target
                .as_str()
                .is_some_and(|s| !s.is_empty() && s != default)
        {
            return false;
        }
    } else if c["milestone"]["goal_available"] != true
        || branch.is_empty()
        || (inherited.is_string()
            && target
                .as_str()
                .is_some_and(|s| !s.is_empty() && s != branch))
    {
        return false;
    }
    c["dependencies"].as_array().is_some_and(|a| {
        a.iter().all(|d| {
            if d["state"] == "done" && d["completion_id"].is_string() {
                return true;
            }
            in_scope
                && d["requires"].is_null()
                && d["implementation_id"].as_str().is_some_and(uuid)
                && match d["availability"].as_str() {
                    Some("integrated") => {
                        d["target_branch"] == branch
                            && sha(&d["source_commit"])
                            && sha(&d["result_commit"])
                    }
                    Some("implemented") => {
                        d["source_commit"].is_null() && d["result_commit"].is_null()
                    }
                    _ => false,
                }
        })
    })
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(super) struct Scope {
    pub id: String,
    pub branch: String,
    target: String,
    revision: u64,
    version: u64,
    protection: String,
    rules: String,
}
impl Scope {
    pub fn load(
        b: &Binding,
        v: &Value,
        query: &impl Fn(&str, Value) -> Result<Value>,
    ) -> Result<Option<Self>> {
        let c = &v["context"];
        if c["milestone"].is_null() {
            return Ok(None);
        }
        let m = &c["milestone"];
        let ticket = field(v, "ticket_id")?;
        let id = field(m, "ticket_id")?;
        let version = m["task_version"].as_u64().ok_or("milestone version")?;
        if !uuid(id)
            || id == ticket
            || v["device_id"] != b.device
            || c["ticket"]["project_id"] != b.project
            || c["ticket"]["id"] != ticket
            || c["ticket"]["type"] != "code"
            || !allowed(c, &b.target)
        {
            return Err("milestone scope".into());
        }
        let parents = c["ancestors"].as_array().ok_or("ancestor")?;
        let parent = parents
            .iter()
            .find(|p| p["ticket_id"] == id && p["task_version"] == version)
            .ok_or("milestone ancestor")?;
        let source = parents
            .iter()
            .find(|p| p["ticket_id"] == m["goal_source"] && p["task_version"] == m["goal_version"])
            .ok_or("goal source")?;
        if field(&source["definition"], "goal")?.trim().is_empty()
            || parent["definition"]["acceptance"]
                .as_array()
                .is_none_or(Vec::is_empty)
        {
            return Err("goal".into());
        }
        let reply = query(
            "manage",
            json!({"kind":"milestone_baseline_read","object_id":ticket}),
        )?;
        let baseline = &reply["context"];
        let branch = field(baseline, "branch")?;
        let revision = reply["row_version"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or("baseline")?;
        let target = c["inherited_target"]
            .as_str()
            .or(c["ticket"]["target_branch"].as_str());
        if baseline["milestone_id"] != id
            || baseline["task_version"] != version
            || baseline["github_id"] != b.github
            || format!("https://github.com/{}.git", field(baseline, "repository")?) != b.remote
            || target != Some(branch)
            || branch == b.target
            || branch == baseline["target_branch"]
            || branch == c["ticket"]["work_branch"]
            || !branch
                .bytes()
                .all(|v| v.is_ascii_alphanumeric() || b"._-/".contains(&v))
            || branch.contains("..")
            || !sha(&baseline["base_commit"])
            || !matches!(baseline["protection"].as_str(), Some("direct" | "pr"))
            || (m["parent_id"].is_null() && baseline["target_branch"] != b.target)
            || [
                "requirements",
                "contract",
                "verification",
                "environment",
                "target_branch",
            ]
            .iter()
            .any(|k| field(baseline, k).is_err())
        {
            return Err("milestone baseline".into());
        }
        Ok(Some(Self {
            id: id.into(),
            branch: branch.into(),
            target: field(baseline, "target_branch")?.into(),
            revision,
            version,
            protection: field(baseline, "protection")?.into(),
            rules: field(baseline, "rules_hash")?.into(),
        }))
    }
    pub fn workspace(&self, report: &mut Value) {
        report["milestone_id"] = json!(self.id);
        report["baseline_revision"] = json!(self.revision);
        report["integration_head"] = report["base_commit"].clone();
        report["target_branch"] = json!(self.branch);
        report["protection"] = json!(self.protection);
        report["rules_hash"] = json!(self.rules);
    }
    pub fn result(
        &self,
        ticket: &str,
        query: &impl Fn(&str, Value) -> Result<Value>,
    ) -> Result<Value> {
        let response = query(
            "manage",
            json!({"kind":"milestone_results","ticket_id":ticket}),
        )?;
        let view = &response["context"];
        let row = &view["current"];
        if view.get("current").is_none()
            || (!row.is_null()
                && (row["ticket_id"] != ticket
                    || row["milestone_id"] != self.id
                    || !matches!(
                        view["status"].as_str(),
                        Some("pending_integration" | "integrated")
                    )
                    || !sha(&row["result_commit"])))
        {
            return Err("unconfirmed milestone result".into());
        }
        Ok(view.clone())
    }
    pub fn reconcile(&self, view: &Value, request: &Value) -> Result<()> {
        let row = &view["current"];
        if row["snapshot_id"] != request["snapshot_id"]
            || row["execution_id"] != request["execution_id"]
            || row["result_commit"] != request["task"]["result_commit"]
            || row["target_branch"] != self.branch
            || row["changed_paths"] != request["task"]["changed_paths"]
            || row["ticket_id"] != request["ticket_id"]
            || row["milestone_id"] != self.id
            || !row["id"].as_str().is_some_and(uuid)
        {
            return Err("milestone receipt mismatch".into());
        }
        Ok(())
    }
}

// Crash recovery uses the same sealed request, even if the first response
// was lost. Never create a new result from an earlier historical version.
pub(super) fn submit(
    scope: &Scope,
    request: &Value,
    query: &impl Fn(&str, Value) -> Result<Value>,
) -> Result<Value> {
    let ticket = field(request, "ticket_id")?;
    let mut view = scope.result(ticket, query)?;
    if view["current"].is_null() {
        let sent = query("complete", request.clone());
        view = scope.result(ticket, query)?;
        if view["current"].is_null() {
            sent?;
            return Err("missing milestone receipt".into());
        }
    }
    scope.reconcile(&view, request)?;
    Ok(view["status"].clone())
}

pub(super) fn progress(
    scope: &Scope,
    ticket: &str,
    query: &impl Fn(&str, Value) -> Result<Value>,
) -> Result<Value> {
    let response = query(
        "manage",
        json!({"kind":"milestone_progress","ticket_id":scope.id}),
    )?;
    let p = &response["context"];
    if p["milestone_id"] != scope.id
        || p["baseline_revision"] != scope.revision
        || field(p, "goal")?.trim().is_empty()
    {
        return Err("scope changed".into());
    }
    let items = p["items"].as_array().ok_or("items")?;
    let item = items
        .iter()
        .find(|i| i["ticket_id"] == ticket)
        .ok_or("missing child")?;
    let total = p["total"].as_u64().ok_or("total")?;
    let implemented = p["implemented"].as_u64().ok_or("implemented")?;
    if total as usize != items.len() || implemented > total {
        return Err("invalid progress".into());
    }
    let next = items.iter().find(|i| i["status"] == "pending_integration");
    let ready = p["ready_for_validation"] == true
        && implemented == total
        && next.is_none()
        && p["gaps"].as_array().is_some_and(Vec::is_empty);
    let step = if let Some(row) = next {
        if scope.protection == "pr" {
            "internal_pr"
        } else if row["ticket_id"] == ticket {
            "integrate"
        } else {
            "queue"
        }
    } else if !ready {
        "waiting"
    } else if p["delivery_gaps"].as_array().is_none_or(|a| !a.is_empty()) {
        if p["parent_id"].is_null() || p["parent_id"] == "00000000-0000-0000-0000-000000000000" {
            "validate"
        } else {
            "parent"
        }
    } else {
        "goal"
    };
    Ok(
        json!({"status":item["status"],"execution":item["result"]["execution_id"],"commit":item["result"]["result_commit"],"step":step,"implemented":implemented,"total":total}),
    )
}

impl Scope {
    // Match the exact tracking commit with the trusted remote. Never mutate
    // a user's checkout or silently use main when origin is out of date.
    pub fn base(&self, b: &Binding, active: &impl Fn() -> bool) -> Result<String> {
        if git(&b.repo, &["remote", "get-url", "origin"])? != b.remote {
            return Err("repository changed".into());
        }
        let local = TaskTree::target_commit(&b.repo, &self.branch)?;
        let tmp = tempfile::tempdir()?;
        let repo = b
            .remote
            .strip_prefix("https://github.com/")
            .and_then(|r| r.strip_suffix(".git"))
            .ok_or("repository")?;
        let api = |suffix: &str| -> Result<Vec<u8>> {
            let path = format!("repos/{repo}{suffix}");
            let bytes = delivery::adapter(
                r"C:\Program Files\GitHub CLI\gh.exe",
                &["api", "--hostname", "github.com", &path],
                tmp.path(),
                &[],
                active,
            )?;
            Ok(bytes)
        };
        let observed: Value = serde_json::from_slice(&api("")?)?;
        if observed["id"] != b.github || !field(&observed, "full_name")?.eq_ignore_ascii_case(repo)
        {
            return Err("repository changed".into());
        }
        // Same order and raw response bytes as Hub's milestone-git.
        let mut hash = sha2::Sha256::new();
        let mut protection = "direct";
        for branch in [&self.target, &self.branch] {
            if !branch
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
                || branch.contains("..")
            {
                return Err("invalid baseline branch".into());
            }
            let raw = api(&format!("/rules/branches/{}", branch.replace('/', "%2F")))?;
            let entries: Vec<Value> = serde_json::from_slice(&raw)?;
            if branch == &self.branch
                && entries
                    .iter()
                    .any(|e| matches!(e["type"].as_str(), Some("pull_request" | "update")))
            {
                protection = "pr";
            }
            hash.update(raw);
        }
        if format!("{:x}", hash.finalize()) != self.rules || protection != self.protection {
            return Err("milestone rules changed".into());
        }
        let head: Value =
            serde_json::from_slice(&api(&format!("/git/ref/heads/{}", self.branch))?)?;
        if head["ref"] != format!("refs/heads/{}", self.branch) || head["object"]["sha"] != local {
            return Err("stale tracking ref".into());
        }
        Ok(local)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    fn fixture() -> Result<(Binding, Value, Value)> {
        let b = Binding {
            repo: ".".into(),
            remote: "https://github.com/example/sample.git".into(),
            device: id()?,
            grant: id()?,
            github: 7,
            target: "main".into(),
            project: id()?,
            allow_delivery: true,
            authorization: None,
        };
        let ms = id()?;
        let outer = id()?;
        let t = id()?;
        let c = json!({"device_id":b.device,"ticket_id":t,"snapshot_id":id()?,"context":{
   "milestone":{"ticket_id":ms,"parent_id":outer,"task_version":2,"goal_available":true,"goal_source":outer,"goal_version":3},
   "ancestors":[{"ticket_id":outer,"task_version":3,"definition":{"goal":"original"}},
   {"ticket_id":ms,"task_version":2,"definition":{"acceptance":[{"id":"AC-1"}]}}],
   "dependencies":[],"ticket":{"type":"code","id":t,"work_branch":"codex/item","project_id":b.project},"inherited_target":"milestone/inner"}});
        let r = json!({"row_version":4,"context":{"milestone_id":ms,"task_version":2,"github_id":7,"repository":"example/sample","branch":"milestone/inner","target_branch":"milestone/outer","base_commit":"a".repeat(40),"protection":"pr","rules_hash":"rules","requirements":"r1","verification":"e2e","contract":"api","environment":"test"}});
        Ok((b, c, r))
    }
    #[test]
    fn nested_baseline_follows_nearest_scope_and_refuses_changed_goals() -> Result<()> {
        let (b, mut c, r) = fixture()?;
        let q = |op: &str, data: Value| {
            assert_eq!(op, "manage");
            assert_eq!(data["kind"], "milestone_baseline_read");
            Ok(r.clone())
        };
        let s = Scope::load(&b, &c, &q)?.unwrap();
        let mut report = json!({"base_commit":"a".repeat(40)});
        s.workspace(&mut report);
        assert_eq!(
            report["milestone_id"],
            c["context"]["milestone"]["ticket_id"]
        );
        assert_eq!(report["target_branch"], "milestone/inner");
        assert_eq!(report["baseline_revision"], 4);
        assert_eq!(report["integration_head"], report["base_commit"]);
        c["context"]["dependencies"] = json!([{"implementation_id":id()?,"availability":"integrated","target_branch":s.branch,"result_commit":"c".repeat(40),"source_commit":"b".repeat(40)}]);
        assert!(allowed(&c["context"], "main"));
        c["context"]["dependencies"][0]["requires"] = json!("merged");
        assert!(!allowed(&c["context"], "main"));
        c["context"]["dependencies"] = json!([]);
        c["context"]["milestone"]["goal_version"] = json!(4);
        assert!(Scope::load(&b, &c, &q).is_err());
        c["context"]["milestone"] = Value::Null;
        c["context"]["inherited_target"] = Value::Null;
        assert!(
            Scope::load(&b, &c, &|_, _| panic!("normal ticket"))
                .unwrap()
                .is_none()
        );
        Ok(())
    }
    #[test]
    fn dropped_handoff_reply_is_reconciled_without_repeating_the_write() -> Result<()> {
        let (b, c, r) = fixture()?;
        let s = Scope::load(&b, &c, &|_, _| Ok(r.clone()))?.unwrap();
        let request = json!({"ticket_id":c["ticket_id"],"execution_id":id()?,"snapshot_id":c["snapshot_id"],"request_id":id()?,"task":{"result_commit":"b".repeat(40),"changed_paths":["a.rs"]}});
        let writes = Cell::new(0);
        let view =
            RefCell::new(json!({"current":null,"history":[{"result_commit":"b".repeat(40)}]}));
        let q = |op: &str, data: Value| {
            if op == "manage" {
                assert_eq!(data["kind"], "milestone_results");
                return Ok(json!({"context":*view.borrow()}));
            }
            assert_eq!(op, "complete");
            assert_eq!(data, request);
            writes.set(writes.get() + 1);
            *view.borrow_mut() = json!({"current":{"ticket_id":data["ticket_id"],"id":id()?,"milestone_id":s.id,"target_branch":s.branch,"snapshot_id":data["snapshot_id"],"execution_id":data["execution_id"],"result_commit":data["task"]["result_commit"],"changed_paths":["a.rs"]},"status":"pending_integration"});
            Err("lost reply".into())
        };
        assert_eq!(submit(&s, &request, &q)?, "pending_integration");
        view.borrow_mut()["status"] = json!("integrated");
        assert_eq!(submit(&s, &request, &q)?, "integrated");
        view.borrow_mut()["current"]["execution_id"] = json!(id()?);
        assert!(submit(&s, &request, &q).is_err());
        assert_eq!(writes.get(), 1);
        Ok(())
    }
    #[test]
    fn handed_off_is_not_validated_and_nested_scopes_never_publish_to_main() -> Result<()> {
        let (b, c, r) = fixture()?;
        let s = Scope::load(&b, &c, &|_, _| Ok(r.clone()))?.unwrap();
        let mut p = json!({"milestone_id":s.id,"baseline_revision":4,"goal":"original","parent_id":id()?,"items":[{"ticket_id":c["ticket_id"],"status":"pending_integration"}],"total":1,"implemented":1,"gaps":[],"delivery_gaps":["delivery"],"ready_for_validation":true});
        let step = |p: &Value| -> Result<Value> {
            Ok(progress(&s, field(&c, "ticket_id")?, &|_, _| {
                Ok(json!({"context":p}))
            })?["step"]
                .clone())
        };
        assert_eq!(step(&p)?, "internal_pr");
        p["items"][0]["status"] = json!("integrated");
        assert_eq!(step(&p)?, "parent");
        p["parent_id"] = Value::Null;
        assert_eq!(step(&p)?, "validate");
        p["delivery_gaps"] = json!([]);
        assert_eq!(step(&p)?, "goal");
        p["baseline_revision"] = json!(5);
        assert!(step(&p).is_err());
        Ok(())
    }
}
