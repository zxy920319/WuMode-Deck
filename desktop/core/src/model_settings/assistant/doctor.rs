//! Desktop runs and the narrowly scoped Hub handoff use the same pinned CLI.
//! The existing encrypted assistant link owns per-binding remote consent.
use super::*;
use crate::tools::onboarding::doctor as client;
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Query {
    pub(crate) action: String,
    pub(crate) operation: String,
    pub(crate) project: String,
    pub(crate) run: String,
    pub(crate) device: String,
}
fn grant(b: &Binding) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(b)?)))
}
pub(super) fn permitted(l: &Link, b: &Binding) -> bool {
    grant(b).is_ok_and(|value| l.doctor.get(&b.project) == Some(&value))
}
fn routes(dir: &Path) -> Result<Value> {
    let mut rows = Vec::new();
    if let Some(l) = load(dir)? {
        for (b, _) in l.grants() {
            rows.push(json!({"project":b.project,"name":b.name(),"device":b.transfer_client(),"hub":permitted(&l,b)}))
        }
    }
    Ok(json!(rows))
}
pub fn invoke(dir: &Path, q: Query, visible: impl Fn() -> bool) -> Result<Value> {
    if q.action == "routes" {
        return routes(dir);
    }
    if !visible() {
        return Err("window".into());
    }
    if q.project.is_empty() {
        return client::invoke(&q, "");
    }
    if q.action == "enable" || q.action == "disable" {
        let c = db(dir)?;
        let raw: Vec<u8> =
            c.query_row("SELECT sealed FROM assistant_link WHERE id=1", [], |row| {
                row.get(0)
            })?;
        let mut l: Link = serde_json::from_slice(&local_data(entropy(), &raw, false)?)?;
        let b = l
            .for_project(&q.project)
            .filter(|b| b.transfer_client() == q.device)
            .ok_or("binding")?;
        let value = grant(b)?;
        if q.action == "enable" {
            l.doctor.insert(q.project, value);
        } else {
            l.doctor.remove(&q.project);
        }
        let sealed = local_data(entropy(), &serde_json::to_vec(&l)?, true)?;
        if !visible()
            || c.execute(
                "UPDATE assistant_link SET sealed=? WHERE id=1 AND sealed=?",
                [sealed, raw],
            )? != 1
        {
            return Err("changed".into());
        }
        return routes(dir);
    }
    let l = load(dir)?.ok_or("link")?;
    let b = l
        .for_project(&q.project)
        .filter(|b| b.transfer_client() == q.device)
        .ok_or("binding")?;
    client::invoke(&q, b.transfer_client())
}
pub(crate) fn query(p: &str, offer: &Value) -> Result<Query> {
    let action = match offer["action"].as_str() {
        Some("doctorCheck") => "check",
        Some("doctorRepair") => "repair",
        Some("doctorRefresh") => "status",
        Some("doctorResume") => "resume",
        Some("doctorCancel") => "cancel",
        _ => return Err("action".into()),
    };
    Ok(Query {
        project: p.into(),
        action: action.into(),
        operation: "cursor.hook".into(),
        run: offer["run_id"].as_str().ok_or("run")?.into(),
        ..Default::default()
    })
}
pub(crate) fn summary(offer: &Value, v: &Value) -> Value {
    let item = if offer["action"] == "doctorCheck" {
        v
    } else {
        &v["items"][0]
    };
    let state = if item["operation"] != "cursor.hook" {
        "unknown"
    } else if matches!(
        item["rollback"].as_str(),
        Some("failed" | "authorization_required" | "skipped_changed")
    ) {
        "unverified"
    } else if v["cancel_requested"] == true && v["state"] != "cancelled" {
        "running"
    } else {
        item["state"].as_str().unwrap_or("unknown")
    };
    let reason = match state {
        "ready" | "healthy" | "verified" => "verified",
        "awaiting_event" => "event",
        "cancelled" => "cancelled",
        "running" => "pending",
        "authorization_required" => "permission",
        "blocked" => "changed",
        _ => "unavailable",
    };
    json!({"run_id":offer["run_id"],"command_id":offer["command_id"],"state":state,"reason":reason,
 "rollback":item["rollback"].as_str().unwrap_or("none"),"observed_at":v["updated_at"].as_u64().or_else(||v["observed_at"].as_u64()).unwrap_or_else(now)})
}
pub(super) fn receive(
    dir: &Path,
    l: &Link,
    b: &Binding,
    instance: &str,
    lease: &Value,
    offer: &Value,
    until: Arc<AtomicU64>,
) -> std::thread::JoinHandle<()> {
    let (dir, l, b, instance, lease, offer) = (
        dir.to_owned(),
        l.clone(),
        b.clone(),
        instance.to_string(),
        lease.clone(),
        offer.clone(),
    );
    std::thread::spawn(move || {
        let perform = || -> Result<()> {
            let active = || -> Result<bool> {
                let current = load(&dir)?.ok_or("link")?;
                Ok(current.origin == l.origin
                    && current.device == l.device
                    && current.for_project(&b.project) == Some(&b)
                    && permitted(&current, &b)
                    && until.load(Ordering::Acquire) > now())
            };
            if !active()? || offer["lease"] != lease["leaseId"] || offer["state"] != "pending" {
                return Ok(());
            }
            let q = query(&b.project, &offer)?;
            if matches!(q.action.as_str(), "cancel" | "resume" | "status") {
                let prior = client::invoke(
                    &Query {
                        action: "status".into(),
                        project: b.project.clone(),
                        run: q.run.clone(),
                        ..Default::default()
                    },
                    b.transfer_client(),
                )?;
                if prior["items"]
                    .as_array()
                    .is_none_or(|a| a.len() != 1 || a[0]["operation"] != "cursor.hook")
                    || !active()?
                {
                    return Ok(());
                }
            }
            let mut result = client::invoke(&q, b.transfer_client()).unwrap_or(Value::Null);
            // Cancel places a marker. Reconcile a paused single-operation run
            // under the CLI run lock. Never resume without a confirmed marker.
            if q.action == "cancel"
                && result["cancel_requested"] == true
                && result["state"] == "partial"
                && active()?
            {
                if let Ok(updated) = client::invoke(
                    &Query {
                        action: "resume".into(),
                        ..q
                    },
                    b.transfer_client(),
                ) {
                    result = updated;
                }
            }
            if active()? {
                let mut data = lease.clone();
                data["doctor"] = summary(&offer, &result);
                l.call(&instance, &b.project, "doctor", data)?;
            }
            Ok(())
        };
        let _ = perform();
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancel_marker_is_not_a_receipt() {
        let offer = json!({"action":"doctorCancel"});
        let mut v = json!({"state":"partial","cancel_requested":true,"items":[{"operation":"cursor.hook","state":"awaiting_event"}]});
        assert_eq!(summary(&offer, &v)["state"], "running");
        v["state"] = json!("cancelled");
        v["items"][0]["state"] = json!("cancelled");
        assert_eq!(summary(&offer, &v)["state"], "cancelled");
        v["items"][0]["rollback"] = json!("failed");
        assert_eq!(summary(&offer, &v)["state"], "unverified");
    }
    #[test]
    fn no_private_evidence_in_report() {
        let offer =
            json!({"action":"doctorRepair","run_id":"run","command_id":"key","operation":"all"});
        assert_eq!(query("p", &offer).unwrap().operation, "cursor.hook");
        let summary = summary(
            &offer,
            &json!({"items":[{"operation":"cursor.hook","state":"awaiting_event","reason":"private"}]}),
        );
        assert_eq!(summary["reason"], "event");
        assert!(!summary.to_string().contains("private"));
    }
}
