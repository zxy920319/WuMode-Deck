//! Compare only current, authorized, execution-bound observations.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn evidence(s: &Value) -> Value {
    let rows = list(s, "rows");
    let turns = crate::meter::turns::review(s);
    let repeats = crate::meter::repeats::review(rows);
    let sequences = list(&repeats, "sequences");
    let mut groups = BTreeMap::new();
    for row in rows {
        if let Some(total) = row["total"].as_u64() {
            let name = text(row, "issue");
            let index = groups.len() + 1;
            let item = groups.entry(name).or_insert((index, 0u64));
            item.1 = item.1.saturating_add(total);
        }
    }
    let issues=groups.into_iter().map(|(name,(i,n))|json!({"index":if name=="未归类"||name.is_empty(){0}else{i},"tokens":n})).collect::<Vec<_>>();
    json!({"pulse":crate::meter::pulse::summarize(rows,&turns,&repeats),"issues":issues,"turns":repeats["turns"],"repeats":repeats,"tests":repeats["testTurns"],"sequences":sequences.len(),
        "recoveries":sequences.iter().filter(|s|s["recovered"]==true).count(),"after":turns["after"],
        "complete":rows.iter().all(|r|matches!(r["usage_basis"].as_str(),Some("response"|"cumulative")) && r["cached"].is_u64())})
}

fn aggregate(view: &Value, key: &str, single: bool) -> Option<Value> {
    let rows = list(view, "items");
    let selected = rows.iter().find(|r| r["ref"] == key)?;
    // An individually authorized local observation is comparable as a whole
    // session only. It has no project, ticket or verifiable completion state.
    if single && selected["source"] == "外部观察" && list(selected, "tickets").is_empty() {
        let u = &selected["usage"];
        let meter = text(u, "meter");
        if meter.len() != 64
            || selected["observation"] != meter
            || key != format!("observed/{meter}")
        {
            return None;
        }
        let uncached = u["input"]
            .as_u64()
            .zip(u["cached"].as_u64())
            .and_then(|(a, b)| a.checked_sub(b));
        return Some(
            json!({"project":null,"done":false,"measured":1,"members":[key],"attempts":1,
            "agents":[selected["agent"]],"models":[u["model"].as_str().unwrap_or("未知")],"complete":false,
            "unassigned":1,"total":u["total"],"input":u["input"],"cached":u["cached"],
            "uncached":uncached,"output":u["output"]}),
        );
    }
    let [ticket] = list(selected, "tickets") else {
        return None;
    };
    let project = &selected["projectId"];
    if !uuid(text(selected, "projectId"))
        || !uuid(ticket.as_str()?)
        || (single && !uuid(text(selected, "execution")))
    {
        return None;
    }
    let mut ids = BTreeSet::new();
    let mut attempts = BTreeSet::new();
    let mut agents = BTreeSet::new();
    let mut models = BTreeSet::new();
    let mut measured = vec![];
    let mut members = vec![];
    let mut done = true;
    let mut covered = view["partial"] != true;
    let mut unassigned = 0;
    for r in rows
        .iter()
        .filter(|r| r["projectId"] == *project && list(r, "tickets").contains(ticket))
    {
        if list(r, "tickets").len() != 1
            || r["meterState"] == "shared"
            || !text(r, "child").is_empty()
        {
            unassigned += 1;
            covered = false;
            continue;
        }
        let id = text(r, "execution");
        if single && r["execution"] != selected["execution"] {
            if !uuid(id) {
                covered = false;
            }
            continue;
        }
        if uuid(id) {
            attempts.insert(id);
        } else {
            covered = false;
        }
        agents.insert(text(r, "agent"));
        members.push(&r["ref"]);
        done &= r["localPhase"] == "done" && r["pendingReceipt"] != true;
        let usage = &r["usage"];
        let meter = text(usage, "meter");
        if meter.is_empty() || !ids.insert(meter) || !uuid(id) {
            covered = false;
            continue;
        }
        covered &= usage["partial"] == false
            && usage["source"] == "WI-068"
            && usage["evidence"]["complete"] == true;
        models.insert(usage["model"].as_str().unwrap_or("未知"));
        measured.push(usage);
    }
    let sum = |k: &str| {
        if measured.is_empty() {
            None
        } else {
            measured.iter().try_fold(0u64, |n, u| {
                n.checked_add(u[k].as_u64()?).filter(|n| *n < 1 << 53)
            })
        }
    };
    let input = sum("input");
    let cached = sum("cached");
    Some(
        json!({"project":project,"ticket":ticket,"done":done&&!members.is_empty(),"measured":measured.len(),"members":members,
        "attempts":attempts.len(),"agents":agents,"models":models,"complete":covered&&!measured.is_empty(),"unassigned":unassigned,
        "total":sum("total"),"input":input,"cached":cached,"uncached":input.zip(cached).and_then(|(a,b)|a.checked_sub(b)),"output":sum("output")}),
    )
}
fn compare(view: &Value, q: &Value) -> Option<Value> {
    if view["scope"] != q["scope"] || !view["scope"].is_string() {
        return None;
    }
    let single = q["single"].as_bool()?;
    let a = aggregate(view, text(q, "a"), single)?;
    let b = aggregate(view, text(q, "b"), single)?;
    if a["project"] != b["project"]
        || list(&a, "members")
            .iter()
            .any(|id| list(&b, "members").contains(id))
    {
        return None;
    }
    let known = |k: &str| matches!(text(q, k), "full" | "local");
    let reason = if a["project"].is_null() {
        "仅对照两份完整会话记录，未核实项目或执行范围，无法计算执行差异。"
    } else if a["complete"] != true || b["complete"] != true {
        "覆盖或计量口径不足"
    } else if a["done"] != true || b["done"] != true {
        "执行结果未全部确认完成"
    } else if a["agents"] != b["agents"]
        || a["models"] != b["models"]
        || list(&a, "models").contains(&json!("未知"))
    {
        "工具或模型不可比"
    } else if known("left") && known("right") && q["left"] != q["right"] {
        "验证范围不同"
    } else if known("left") != known("right") {
        "验证范围未知"
    } else {
        ""
    };
    let delta = if reason.is_empty() {
        a["total"]
            .as_i64()
            .zip(b["total"].as_i64())
            .map(|(a, b)| a - b)
    } else {
        None
    };
    let percent = delta
        .zip(b["total"].as_u64())
        .filter(|(_, n)| *n != 0)
        .map(|(d, n)| 100. * d as f64 / n as f64);
    Some(json!({"a":a,"b":b,"reason":reason,"delta":delta,"percent":percent}))
}
pub(crate) fn query(dir: &Path, q: &Value) -> Result<Value, String> {
    let view = super::query(dir, q["hub"] == true)?;
    compare(&view, q).ok_or_else(|| "会话范围已变化，请刷新后选择同一项目的两个对象。".into())
}

#[test]
fn same_scope_only_and_no_percent_for_zero() {
    let row = |i: u32, t: u32, n: u64| json!({"ref":i.to_string(),"projectId":format!("{:036}",1),"execution":format!("12345678-1000-4000-8000-{i:012}"),"tickets":[format!("12345678-1000-4000-8000-{t:012}")],"localPhase":"done","usage":{"source":"WI-068","model":"test","partial":false,"evidence":{"complete":true},"meter":i.to_string(),"total":n}});
    let mut v = json!({"scope":"s","items":[row(1,1,100),row(2,1,50),row(3,2,120)]});
    for r in v["items"].as_array_mut().unwrap() {
        r["projectId"] = json!("12345678-1000-4000-8000-000000000003");
    }
    let mut q = json!({"scope":"s","single":false,"a":"1","b":"3"});
    let result = compare(&v, &q).unwrap();
    assert_eq!(result["delta"], 30);
    assert_eq!(result["percent"], 25.0);
    q["left"] = json!("full");
    q["right"] = json!("local");
    assert!(compare(&v, &q).unwrap()["delta"].is_null());
    q["single"] = true.into();
    q["b"] = "2".into();
    q["right"] = "full".into();
    let result = compare(&v, &q).unwrap();
    assert_eq!(result["a"]["total"], 100);
    assert_eq!(result["b"]["total"], 50);
    v["items"][1]["usage"]["total"] = 0.into();
    assert!(compare(&v, &q).unwrap()["percent"].is_null());
    v["items"][1]["localPhase"] = "failed".into();
    assert!(compare(&v, &q).unwrap()["delta"].is_null());
    v["items"][1]["tickets"] = json!(["one", "two"]);
    assert!(compare(&v, &q).is_none());
}

#[test]
fn observed_pair_does_not_infer_execution_or_cost() {
    let row = |id: &str| {
        json!({"ref":format!("observed/{id}"),"source":"外部观察","tickets":[],
        "observation":id,"usage":{"meter":id,"input":100,"output":20,"cached":80,"total":120}})
    };
    let mut v = json!({"scope":"local","items":[row(&"a".repeat(64)),row(&"b".repeat(64))]});
    let q =
        json!({"scope":"local","single":true,"a":v["items"][0]["ref"],"b":v["items"][1]["ref"]});
    let result = compare(&v, &q).unwrap();
    assert_eq!(result["a"]["uncached"], 20);
    assert_eq!(result["b"]["total"], 120);
    assert!(result["percent"].is_null());
    assert!(result["delta"].is_null());
    v["items"][0]["observation"] = Value::Null;
    assert!(compare(&v, &q).is_none());
}
