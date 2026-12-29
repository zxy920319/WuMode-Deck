//! One explicitly selected v4 archive. No persistent cache, path or transcript export.
use super::*;
use ruzstd::decoding::StreamingDecoder;
use std::io::Read;

const ERROR: &str = "无法核对 DSH 记录，请选择完整的本机 session.v4.jsonl.zstd。";
const MAX: u64 = 128 * 1024 * 1024;
const SAFE: u64 = 1 << 53;

fn model(v: &Value) -> &str {
    match v.as_str() {
        Some(
            s @ ("deepseek-chat" | "deepseek-reasoner" | "deepseek-v4-pro" | "deepseek-v4-flash"
            | "deepseek-v3.2" | "deepseek-v3.1"),
        ) => s,
        _ => "未知",
    }
}

fn counts(u: &Value) -> Option<(u64, u64, u64)> {
    let a = u["inputTokens"].as_u64()?;
    let b = u["outputTokens"].as_u64()?;
    let t = u["totalTokens"].as_u64()?;
    (a.checked_add(b)? == t && t < SAFE).then_some((a, b, t))
}

fn summarize(bytes: &[u8]) -> Option<Value> {
    let mut keys = HashMap::new();
    let mut rows: Vec<Value> = Vec::new();
    let mut missing = 0;
    let mut latest = None;
    for line in bytes.split(|&v| v == b'\n') {
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        if line.len() > 8 * 1024 * 1024 {
            return None;
        }
        let v: Value = serde_json::from_slice(line).ok()?;
        if v["type"] != "assistant/message" {
            continue;
        }
        let d = &v["data"];
        let source = &d["message"]["source"];
        let response = &source["replayState"]["response"];
        let Some(id) = response["responseId"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && s.len() <= 512)
        else {
            missing += 1;
            continue;
        };
        let time = v["time"]
            .as_i64()
            .filter(|n| (946684800000..4102444800000).contains(n));
        latest = latest.max(time);
        let name = model(&response["model"]);
        let key = format!("{:x}", Sha256::digest(id.as_bytes()));
        // The stream and final event describe the same response. Never sum frames.
        let mut usage = counts(&d["usage"]);
        if let Some(last) = d["stream"]
            .as_array()
            .and_then(|a| a.iter().rev().find_map(|e| e["chunk"].get("usage")))
        {
            if counts(last) != usage {
                usage = None
            }
        }
        let row = json!({"id":key,"model":name,"input":usage.map(|u|u.0),"output":usage.map(|u|u.1),"total":usage.map(|u|u.2),"usage_basis":"response"});
        if let Some(&i) = keys.get(&key) {
            let previous: &mut Value = &mut rows[i];
            if previous != &row {
                if previous["model"] != name {
                    previous["model"] = "未知".into()
                }
                for field in ["input", "output", "total"] {
                    previous[field] = Value::Null
                }
            }
        } else {
            keys.insert(key, rows.len());
            rows.push(row);
        }
    }
    if rows.is_empty() {
        return None;
    }
    let mut report = sources::snapshot(&json!({"rows":rows}));
    report["agent"] = "DSH".into();
    report["format"] = "session.v4".into();
    report["input"] = Value::Null;
    report["atMs"] = json!(latest);
    report.as_object_mut()?.remove("timed");
    report["unattributed"] = json!(missing);
    report["known"] = json!(rows.iter().filter(|r| r["total"].is_u64()).count());
    for k in ["input", "output", "total"] {
        report["totals"][k] = json!(sum(&rows, k));
    }
    Some(report)
}

fn decode(input: &[u8]) -> Option<Value> {
    let mut rest = input;
    let mut raw = Vec::new();
    let mut frames = 0;
    while !rest.is_empty() {
        frames += 1;
        if frames > 16384 {
            return None;
        }
        let mut frame = StreamingDecoder::new_with_max_window_size(rest, 16 * 1024 * 1024).ok()?;
        let limit = MAX + 1 - raw.len() as u64;
        frame.by_ref().take(limit).read_to_end(&mut raw).ok()?;
        let (next, state) = frame.into_parts();
        if raw.len() as u64 > MAX || next.len() >= rest.len() || !state.is_finished() {
            return None;
        }
        if let Some(check) = state.get_checksum_from_data() {
            if state.get_calculated_checksum() != Some(check) {
                return None;
            }
        }
        rest = next;
    }
    summarize(&raw)
}

pub(super) fn read(path: &Path) -> Result<Value, String> {
    let _pins = crate::scan::local_directory(path.parent().ok_or(ERROR)?).map_err(|_| ERROR)?;
    if path.file_name().and_then(|s| s.to_str()) != Some("session.v4.jsonl.zstd") {
        return Err(ERROR.into());
    }
    let mut f = open(path).map_err(|_| ERROR)?;
    let len = f.metadata().map_err(|_| ERROR)?.len();
    if len == 0 || len > MAX / 4 {
        return Err(ERROR.into());
    }
    let mut bytes = Vec::new();
    f.by_ref()
        .take(len + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ERROR)?;
    if bytes.len() as u64 != len {
        return Err(ERROR.into());
    }
    decode(&bytes).ok_or_else(|| ERROR.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: &str, t: u64) -> Value {
        let u = json!({"inputTokens":10,"outputTokens":t-10,"totalTokens":t});
        json!({"type":"assistant/message","data":{"message":{"content":"private sample","source":{"replayState":{"response":{"responseId":id,"model":"deepseek-chat"}}}},"usage":u,"stream":[{"chunk":{"usage":u}}]}})
    }
    #[test]
    fn selected_archive_is_ephemeral_and_truncation_is_rejected() {
        use ruzstd::encoding::{CompressionLevel, compress_to_vec};
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("session.v4.jsonl.zstd");
        let request = json!({"action":"dsh_snapshot"});
        let mut bytes = Vec::new();
        for id in ["first", "first", "second"] {
            let record = format!("{}\n", row(id, 12));
            bytes.extend(compress_to_vec(
                record.as_bytes(),
                CompressionLevel::Fastest,
            ));
        }
        std::fs::write(&file, &bytes).unwrap();
        assert!(execute(tmp.path(), &request, None).is_err());
        let load = || execute(tmp.path(), &request, Some(&file));
        let v = load().unwrap();
        assert_eq!(v["known"], 2);
        assert_eq!(v["totals"]["total"], 24);
        assert_eq!(v, load().unwrap());
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
        bytes.pop();
        std::fs::write(&file, &bytes).unwrap();
        assert!(load().is_err());
    }
    #[test]
    fn replay_conflict_and_unattributed() {
        let a = row("private response", 12);
        let b = row("private response", 13);
        let c = row("", 12);
        let ok = summarize(format!("{a}\n{a}\n{c}").as_bytes()).unwrap();
        assert_eq!(ok["totals"]["total"], 12);
        assert_eq!(ok["known"], 1);
        assert_eq!(ok["unattributed"], 1);
        assert!(!ok.to_string().contains("private"));
        let conflict = summarize(format!("{a}\n{b}\n{a}").as_bytes()).unwrap();
        assert_eq!(conflict["known"], 0);
        assert!(conflict["totals"]["total"].is_null());
        let mut bad = a;
        bad["data"]["usage"]["inputTokens"] = json!(11);
        assert_eq!(summarize(bad.to_string().as_bytes()).unwrap()["known"], 0);
        assert!(decode(b"invalid").is_none());
    }
}
