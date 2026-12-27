//! Conditional merge is a one-shot action of an individually authorized
//! delivery. Never enroll the PR in a server-side queue that can outlive
//! withdrawal of this computer's permission.
use super::*;
use crate::review::PullRequest;

pub(super) fn enabled(dir: &Path, b: &Binding, info: &Value) -> Result<bool> {
    let granted = &info["mergePermission"];
    Ok(granted["revision"].as_str().is_some_and(uuid)
        && info["mergeAttempted"].is_null()
        && crate::model_settings::assistant::merge_permission(dir, b, true)? == *granted)
}

fn approved(rows: &Value, head: &str) -> bool {
    let Some(rows) = rows.as_array().filter(|v| v.len() < 100) else {
        return false; // Unknown or incomplete review history.
    };
    // GitHub returns reviews chronologically. An approval of an older head
    // never counts, even when the repository keeps stale approvals.
    let mut latest = std::collections::HashMap::new();
    for row in rows {
        let Some(id) = row["user"]["id"].as_u64() else {
            return false;
        };
        match row["state"].as_str() {
            Some("COMMENTED") => continue,
            Some("DISMISSED" | "CHANGES_REQUESTED" | "APPROVED") => {
                latest.insert(id, row);
            }
            _ => return false,
        }
    }
    !latest.values().any(|r| r["state"] == "CHANGES_REQUESTED")
        && latest.values().any(|r| {
            r["state"] == "APPROVED"
                && r["commit_id"] == head
                && matches!(
                    r["author_association"].as_str(),
                    Some("OWNER" | "MEMBER" | "COLLABORATOR")
                )
        })
}

pub(super) struct MergeRequest<'a> {
    pub binding: &'a Binding,
    pub info: &'a Value,
    pub current: &'a Value,
    pub locator: &'a PullRequest,
}
pub(super) fn attempt(
    MergeRequest {
        binding: b,
        info,
        current,
        locator,
    }: MergeRequest<'_>,
    get: &impl Fn(&str, &str) -> Result<String>,
    authorized: impl Fn() -> Result<bool>,
    reserve: impl FnOnce() -> Result<bool>,
    put: impl FnOnce(&str, Value) -> Result<()>,
) -> Result<()> {
    let p = &info["packet"];
    let repo = b
        .remote
        .strip_prefix("https://github.com/")
        .and_then(|v| v.strip_suffix(".git"))
        .ok_or("repository")?;
    let number = p["pr"].as_u64().ok_or("number")?;
    let head = field(p, "head")?;
    let base = field(info, "mergeBase")?;
    let branch = field(info, "branch")?;
    let method = field(&current["context"]["repository"], "merge_method")?;
    if p["url"] != format!("https://github.com/{repo}/pull/{number}")
        || !branch.starts_with("codex/")
        || branch == b.target
        || current["context"]["ticket"]["work_branch"] != branch
        || current["context"]["ticket"]["target_branch"] != b.target
        || current["row_version"] != info["version"]
        || !matches!(method, "merge" | "rebase" | "squash")
        || !authorized()?
        || !locator.green_for_merge(head, get)?
    {
        return Ok(());
    }
    let path = format!("repos/{repo}/pulls/{number}");
    let read = |url: &str, jq: &str| -> Result<Value> { Ok(serde_json::from_str(&get(url, jq)?)?) };
    let reviews = read(
        &format!("{path}/reviews?per_page=100"),
        "map({user:{id:.user.id},state,commit_id,author_association}) | @json",
    )?;
    if !approved(&reviews, head) {
        return Ok(());
    }
    let target = b.target.replace('/', "%2F");
    let protected = read(
        &format!("repos/{repo}/branches/{target}"),
        "{protected,sha:.commit.sha} | @json",
    )?;
    if protected["protected"] != true || protected["sha"] != base {
        return Ok(());
    }
    // Query the live PR last. Never use administrator overrides, bypasses,
    // client-supplied SHAs or an earlier mergeability result.
    let pr = read(
        &path,
        "{number,state,draft,merged,mergeable,mergeable_state,head:{ref:.head.ref,sha:.head.sha,id:.head.repo.id},base:{ref:.base.ref,sha:.base.sha,id:.base.repo.id}} | @json",
    )?;
    if pr["number"] != number
        || pr["state"] != "open"
        || pr["draft"] != false
        || pr["merged"] != false
        || pr["mergeable"] != true
        || pr["mergeable_state"] != "clean"
        || pr["base"]["id"] != b.github
        || pr["head"]["id"] != b.github
        || pr["base"]["ref"] != b.target
        || pr["head"]["ref"] != branch
        || pr["head"]["sha"] != head
        || pr["base"]["sha"] != base
        || !authorized()?
        || !reserve()?
        || !authorized()?
    {
        return Ok(());
    }
    // The durable attempt is recorded before the single PUT. Reconciliation
    // reads GitHub again even after a timeout and never resends this write.
    put(
        &format!("{path}/merge"),
        json!({"sha":head,"merge_method":method}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_current_protected_reviewed_green_pr_can_merge() -> Result<()> {
        let binding = Binding {
            project: id()?,
            device: id()?,
            repo: PathBuf::new(),
            github: 42,
            target: "main".into(),
            remote: "https://github.com/example/demo.git".into(),
            grant: id()?,
            allow_delivery: true,
            authorization: None,
        };
        let head = "1".repeat(40);
        let base = "2".repeat(40);
        let url = "https://github.com/example/demo/pull/42";
        let locator = PullRequest::parse(url)?;
        let info = json!({"packet":{"pr":42,"url":url,"head":head},"mergeBase":base,"branch":"codex/test","version":2});
        let current = json!({"row_version":2,"context":{"repository":{"merge_method":"merge"},"ticket":{"work_branch":"codex/test","target_branch":"main"}}});
        for case in [
            "pass",
            "pending",
            "skipped",
            "failed",
            "empty",
            "unapproved",
            "stale review",
            "blocked",
            "conflict",
            "head changed",
            "retargeted",
            "fork",
            "base changed",
            "unprotected",
            "revoked",
            "duplicate",
        ] {
            let get = |url: &str, _: &str| -> Result<String> {
                let result = if url.contains("/check-runs?") {
                    match case {
                        "empty" => json!([0, [], []]),
                        "failed" => json!([1, [head], [["completed", "failure"]]]),
                        "skipped" => json!([1, [head], [["completed", "skipped"]]]),
                        "pending" => json!([1, [head], [["in_progress", null]]]),
                        _ => json!([1, [head], [["completed", "success"]]]),
                    }
                } else if url.contains("/status?") {
                    json!([head, 0, "pending", []])
                } else if url.contains("/reviews?") {
                    let mut reviews = json!([{"user":{"id":8},"state":"APPROVED","commit_id":head,"author_association":"MEMBER"}]);
                    match case {
                        "unapproved" => reviews = json!([]),
                        "stale review" => reviews[0]["commit_id"] = json!(base),
                        "blocked" => reviews
                            .as_array_mut()
                            .unwrap()
                            .push(json!({"user":{"id":8},"state":"CHANGES_REQUESTED"})),
                        _ => (),
                    }
                    reviews
                } else if url.contains("/branches/") {
                    json!({"protected":case!="unprotected","sha":base})
                } else {
                    assert_eq!(url, "repos/example/demo/pulls/42");
                    let mut pr = json!({"number":42,"merged":false,"draft":false,"mergeable":true,"mergeable_state":"clean","state":"open",
                        "head":{"id":42,"ref":"codex/test","sha":head},"base":{"id":42,"ref":"main","sha":base}});
                    match case {
                        "conflict" => pr["mergeable"] = json!(false),
                        "head changed" => pr["head"]["sha"] = json!(base),
                        "retargeted" => pr["base"]["ref"] = json!("another"),
                        "fork" => pr["head"]["id"] = json!(88),
                        "base changed" => pr["base"]["sha"] = json!(head),
                        _ => (),
                    }
                    pr
                };
                Ok(result.to_string())
            };
            let reserved = std::cell::Cell::new(false);
            let mut merged = false;
            attempt(
                MergeRequest {
                    binding: &binding,
                    info: &info,
                    current: &current,
                    locator: &locator,
                },
                &get,
                || Ok(case != "revoked" || !reserved.get()),
                || {
                    reserved.set(true);
                    Ok(case != "duplicate")
                },
                |path, body| {
                    assert_eq!(path, "repos/example/demo/pulls/42/merge");
                    assert_eq!(body, json!({"sha":head,"merge_method":"merge"}));
                    merged = true;
                    Ok(())
                },
            )?;
            assert_eq!(merged, case == "pass", "{case}");
        }
        Ok(())
    }
}
