use std::path::{Path, PathBuf};

pub fn latest_codex() -> Result<PathBuf, String> {
    let home = std::env::var_os("CODEX_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".codex")))
        .ok_or("找不到 Codex 目录，请手动选择会话文件。")?;
    latest(&home.join("sessions"))
        .ok_or_else(|| "未找到可读取的 Codex 会话，请先使用 Codex 或手动选择会话文件。".into())
}

fn latest(root: &Path) -> Option<PathBuf> {
    let mut pending = vec![(root.to_owned(), 0)];
    let mut best = None;
    while let Some((dir, depth)) = pending.pop() {
        let Ok(_pins) = crate::scan::local_directory(&dir) else {
            continue;
        };
        let Ok(entries) = dir.read_dir() else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if depth < 3 {
                if name.len() == if depth == 0 { 4 } else { 2 }
                    && name.bytes().all(|b| b.is_ascii_digit())
                {
                    pending.push((entry.path(), depth + 1));
                }
                continue;
            }
            if !name.starts_with("rollout-") || !name.ends_with(".jsonl") {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            let Ok(time) = meta.modified() else { continue };
            if !meta.is_file() || meta.len() == 0 {
                continue;
            }
            let candidate = (time, entry.path());
            if best.as_ref().is_none_or(|old| &candidate > old)
                && super::selected(&candidate.1).is_ok()
            {
                best = Some(candidate);
            }
        }
    }
    best.map(|(_, path)| path)
}

#[test]
fn finds_only_recent_nonempty_rollouts_in_date_directories() {
    let tmp = tempfile::tempdir().unwrap();
    let day = tmp.path().join("2026/01/02");
    std::fs::create_dir_all(&day).unwrap();
    std::fs::write(day.join("other.jsonl"), "x").unwrap();
    std::fs::write(day.join("rollout-empty.jsonl"), "").unwrap();
    std::fs::write(tmp.path().join("rollout-root.jsonl"), "x").unwrap();
    assert!(latest(tmp.path()).is_none());
    let old = day.join("rollout-old.jsonl");
    std::fs::write(&old, "x").unwrap();
    std::fs::File::options()
        .write(true)
        .open(old)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    let file = day.join("rollout-current.jsonl");
    std::fs::write(&file, "x").unwrap();
    assert_eq!(latest(tmp.path()), Some(file));
}
