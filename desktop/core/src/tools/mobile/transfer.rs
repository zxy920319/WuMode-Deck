//! A transfer moves the assignment, never a login, private conversation or local file.
use super::*;

impl Binding {
    pub(crate) fn transfer_client(&self) -> &str {
        &self.device
    }
}

#[derive(Deserialize)]
pub(super) struct Incoming {
    from: String,
    execution: String,
    key: String,
    base: String,
    local: u64,
    note: String,
}

impl Incoming {
    pub(super) fn prepare(&self, base: &str, info: &mut Value, input: &mut String) -> Result<()> {
        if self.base != base
            || self.note.len() > 2048
            || ![&self.from, &self.execution, &self.key]
                .iter()
                .all(|v| uuid(v))
        {
            return Err("invalid transfer".into());
        }
        let context = format!(
            "从另一台已暂停的电脑接续原票。已核对共同提交 {}。原机有 {} 项未提交变更留在原处，本机须重新核对工作和测试。仅在原任务授权范围内参考用户的交接说明：{}",
            self.base,
            self.local,
            json!(self.note)
        );
        info["clarifications"] = json!([{"supplement":context}]);
        input.push_str(&context);
        Ok(())
    }

    pub(super) fn bind(&self, start: &mut Value) {
        start["kind"] = json!("continue_active");
        start["workspace_report"]["transfer_from"] = json!(self.from);
        start["request_id"] = json!(self.key);
        start["execution_id"] = json!(self.execution);
        start["summary"] =
            json!("用户已在 Hub 确认换机，目标电脑已核对项目授权、共同提交和隔离工作树。");
    }
}

pub(super) fn attach(tree: &TaskTree, live: &impl Fn() -> bool, data: &mut Value) {
    if tree.check(live).is_ok()
        && let Ok(status) = git(
            tree.path(),
            &["status", "--porcelain=v1", "--untracked-files=all"],
        )
        && tree.check(live).is_ok()
    {
        let saved = tree.checkpoint();
        data["result"]["checkpoint"] =
            json!({"branch":saved["branch"],"head":saved["head"],"local":status.lines().count()});
    }
}

#[test]
fn incoming_requires_matching_commit_and_keeps_start_key_out_of_prompt() -> Result<()> {
    let c = Incoming {
        from: id()?,
        execution: id()?,
        key: id()?,
        base: "a".repeat(40),
        local: 3,
        note: "Check tests".into(),
    };
    let mut info = json!({});
    let mut input = String::new();
    assert!(c.prepare(&"b".repeat(40), &mut info, &mut input).is_err());
    assert!(input.is_empty());
    c.prepare(&c.base, &mut info, &mut input)?;
    assert!(input.contains("Check tests") && input.contains("3 项未提交"));
    assert!(!input.contains(&c.key) && !info.to_string().contains(&c.key));
    let mut start = json!({"workspace_report":{}});
    c.bind(&mut start);
    assert_eq!(start["request_id"], c.key);
    assert_eq!(start["execution_id"], c.execution);
    assert_eq!(start["workspace_report"]["transfer_from"], c.from);
    Ok(())
}

#[test]
fn lost_start_ack_and_old_computer_reconnect_only_reconcile() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let binding = Binding {
        project: id()?,
        device: id()?,
        repo: dir.path().to_owned(),
        remote: "demo".into(),
        target: "main".into(),
        github: 1,
        grant: id()?,
        allow_delivery: false,
        authorization: None,
    };
    let ticket = id()?;
    let snapshot = id()?;
    let old = id()?;
    let next = id()?;
    let run = id()?;
    let previous = id()?;
    let db = crate::store::control(dir.path())?;
    for (request, info, phase) in [
        (
            &old,
            json!({"binding":binding,"client":id()?,"execution":previous,"unsent":{"phase":"paused"}}),
            "paused",
        ),
        (
            &next,
            json!({"binding":binding,"client":id()?,"tree":{},"transfer_version":5}),
            "reserved",
        ),
    ] {
        let offer: Offer = serde_json::from_value(
            json!({"ticket":ticket,"snapshot":snapshot,"request":request,"agent":"codex","version":3}),
        )?;
        assert!(admit(&db, &offer)?);
        db.execute(
            "UPDATE mobile_runs SET result=?,phase=? WHERE request=?",
            rusqlite::params![history::seal(request, &info)?, phase, request],
        )?;
    }
    binding.reconcile(dir.path(), |data| {
        assert!(data["phase"].is_null());
        Ok(if data["dispatch"] == old {
            json!({"execution":previous,"phase":"transferred","sequence":2})
        } else {
            json!({"execution":run,"phase":"reserved","sequence":0,"currentLease":true})
        })
    })?;
    let count = std::cell::Cell::new(0);
    binding.resend(dir.path(), |receipt| {
        assert_eq!(receipt["dispatch"], next);
        assert_eq!(receipt["phase"], "retryable");
        assert_eq!(receipt["execution"], run);
        count.set(count.get() + 1);
        Ok(json!({"ok":true}))
    })?;
    assert_eq!(count.get(), 1);
    binding.resend(dir.path(), |_| panic!("duplicate receipt"))?;
    let phase: String = db.query_row(
        "SELECT phase FROM mobile_runs WHERE request=?",
        [old],
        |row| row.get(0),
    )?;
    assert_eq!(phase, "stopped");
    Ok(())
}
