use super::*;

// Read through the pinned CLI. No project data is written to the catalog.
impl Project {
    pub fn project_brief(&self, ticket: Option<&str>) -> Result<Value> {
        if self.access_pending {
            return Err("restricted");
        }
        let thread = thread()?;
        let tmp = tempfile::tempdir().map_err(|_| "directory")?;
        let client = Client::local(&thread, tmp.path())?;
        let check = || -> Result<Value> {
            let status = client.invoke(&self.args("status"))?;
            self.check(
                &thread,
                &status,
                &client.invoke(&self.args("capabilities"))?,
            )?;
            Ok(status)
        };
        let before = check()?;
        let context = |id: &str| -> Result<Value> {
            if !valid(id) {
                return Err("changed");
            }
            let body =
                serde_json::to_vec(&serde_json::json!({"ticket_id":id})).map_err(|_| "invalid")?;
            let row = parse_reply(client.run(&self.args("context"), &body, 45)?)?;
            if row["session_id"] != before["session_id"]
                || row["device_id"] != self.device_id
                || row["ticket_id"] != id
                || row["context"]["ticket"]["project_id"] != self.project_id
            {
                return Err("changed");
            }
            Ok(row)
        };
        let row = ticket.map(context).transpose()?;
        let mut args = self.args("brief");
        if let Some(ref r) = row {
            args.extend([
                "--ticket",
                r["ticket_key"].as_str().ok_or("changed")?,
                "--intent",
                "implement",
            ]);
        } else {
            args.extend(["--intent", "overview"]);
        }
        let value = client.invoke(&args)?;
        if let Some(id) = ticket {
            let fresh = context(id)?;
            let f = &value["verified"];
            if f["snapshot_id"].as_str().is_none()
                || f["snapshot_id"] != fresh["snapshot_id"]
                || f["row_version"] != fresh["row_version"]
                || f["ticket_id"] != id
                || f["context_changed"] != false
                || f["charter_changed"] != false
            {
                return Err("changed");
            }
        }
        let after = check()?;
        if before["session_id"] != after["session_id"]
            || before["context"]["grant_id"] != after["context"]["grant_id"]
        {
            return Err("restricted");
        }
        project_fields(&value, &self.project_id, &self.workspace_id, ticket)
    }
}

fn project_fields(
    reply: &Value,
    project: &str,
    workspace: &str,
    ticket: Option<&str>,
) -> Result<Value> {
    let fields = &reply["verified"];
    if fields["project_id"] != project
        || fields["workspace_id"] != workspace
        || fields["ticket_id"].as_str() != ticket
        || reply["source"]
            != if ticket.is_some() {
                "board.context"
            } else {
                "board.overview"
            }
        || !reply["unconfirmed"].is_array()
    {
        return Err("changed");
    }
    let mut result = serde_json::Map::new();
    for key in [
        "project_id",
        "ticket_id",
        "ticket_key",
        "task_version",
        "title",
        "goal",
        "inherited_goal",
        "mission",
        "objective",
        "guidance",
        "instruction_revision",
        "requirements",
        "state",
        "ready",
    ] {
        if let Some(value) = fields.get(key) {
            result.insert(key.into(), value.clone());
        }
    }
    result.insert("gaps".into(), reply["unconfirmed"].clone());
    Ok(Value::Object(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matching_brief_only() {
        let reply = serde_json::json!({"source":"board.overview","verified":{"project_id":"p","workspace_id":"w","goal":"test","instruction_revision":"3","private":"hidden"},"unconfirmed":["missing"]});
        let r = project_fields(&reply, "p", "w", None).unwrap();
        assert_eq!(r["goal"], "test");
        assert_eq!(r["instruction_revision"], "3");
        assert!(r.get("private").is_none());
        assert!(project_fields(&reply, "other", "w", None).is_err());
        assert!(project_fields(&reply, "p", "w", Some("t")).is_err());
        assert!(project_fields(&reply, "p", "other", None).is_err());
    }
}
