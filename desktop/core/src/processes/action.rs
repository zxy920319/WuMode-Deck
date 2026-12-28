use super::*;
use rusqlite::params;

#[derive(serde::Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pid: u32,
    birth: String,
}
#[derive(Serialize)]
pub struct Outcome {
    pub pid: u32,
    pub status: &'static str,
}

fn fingerprint(row: &Row) -> Result<[u8; 32]> {
    let target: [u8; 32] = Sha256::new()
        .chain_update(b"stop-v1")
        .chain_update(row.pid.to_le_bytes())
        .chain_update(&row.birth)
        .chain_update(row.path.as_deref().ok_or("missing path")?)
        .finalize()
        .into();
    Ok(target)
}
#[derive(Serialize)]
pub(super) struct Receipt {
    id: i64,
    stamp: i64,
    pub(super) status: String,
    pub(super) matching_pid: Option<u32>,
}
pub(super) fn history(dir: &Path, rows: &[Row]) -> Result<Vec<Receipt>> {
    let active: BTreeMap<_, _> = rows
        .iter()
        .filter_map(|r| Some((fingerprint(r).ok()?, r.pid)))
        .collect();
    let db = db(dir)?;
    let mut stmt =
        db.prepare("SELECT id,stamp,status,target FROM stop_log ORDER BY id DESC LIMIT 50")?;
    Ok(stmt
        .query_map([], |r| {
            let target: [u8; 32] = r.get(3)?;
            Ok(Receipt {
                id: r.get(0)?,
                stamp: r.get(1)?,
                status: r.get(2)?,
                matching_pid: active.get(&target).copied(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}
impl Snapshot {
    fn confirmation_start(&self) -> std::time::Instant {
        if self.created.elapsed().as_secs() < 60 {
            self.created
        } else {
            std::time::Instant::now()
        }
    }

    fn find(&self, key: &Selection) -> Result<&Row> {
        if key.birth.is_empty() {
            return Err("refresh required".into());
        }
        self.rows
            .iter()
            .find(|r| r.pid == key.pid && r.birth == key.birth && r.path.is_some())
            .ok_or_else(|| "unknown selection".into())
    }
    pub fn analysis_info(&self, key: &Selection) -> Result<(&str, serde_json::Value)> {
        let row = self.find(key)?;
        let name = row.name.as_str();
        if name.is_empty() || name.len() > 255 || name.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')) {
            return Err("invalid process name".into());
        }
        let handle = handle(row.pid, false).ok_or("process no longer available")?;
        let path = row.path.as_deref().ok_or("missing path")?;
        if birth(handle.0).map(|v| v.to_string()).as_ref() != Some(&row.birth)
            || image(handle.0).as_deref() != Some(path) {
            return Err("process changed".into());
        }
        Ok((name, version_labels(path)))
    }
    pub fn same_image(&self, key: &Selection) -> Result<Vec<u32>> {
        let path = self.find(key)?.path.as_deref().ok_or("unknown image")?;
        Ok(self
            .rows
            .iter()
            .filter(|r| r.path.as_deref().is_some_and(|p| marker(p) == marker(path)))
            .map(|r| r.pid)
            .collect())
    }
    pub fn known(
        &self,
        dir: &Path,
        key: &Selection,
        value: bool,
        confirm: impl FnOnce(&str) -> bool,
    ) -> Result<bool> {
        let row = self.find(key)?;
        let path = row.path.as_deref().ok_or("unknown image")?;
        let matches = || {
            handle(row.pid, false).is_some_and(|h| {
                birth(h.0).map(|t| t.to_string()) == Some(row.birth.clone())
                    && image(h.0).as_ref() == row.path.as_ref()
            })
        };
        if !matches() {
            return Err("identity changed".into());
        }
        let start = self.confirmation_start();
        if !confirm(path) || start.elapsed().as_secs() >= 60 {
            return Ok(false);
        }
        if !matches() {
            return Err("identity changed".into());
        }
        let conn = db(dir)?;
        if value {
            conn.execute(
                "INSERT OR IGNORE INTO known_images(image) VALUES(?)",
                [marker(path)],
            )?;
        } else {
            conn.execute("DELETE FROM known_images WHERE image=?", [marker(path)])?;
        }
        Ok(true)
    }
    pub fn stop(
        &self,
        dir: &Path,
        keys: &[Selection],
        live: impl Fn() -> bool,
        confirm: impl FnOnce(&str) -> bool,
    ) -> Result<Vec<Outcome>> {
        if !live() || keys.is_empty() || keys.len() > 10 {
            return Err("invalid selection".into());
        }
        let start = self.confirmation_start();
        let mut unique = BTreeSet::new();
        let mut rows = Vec::new();
        let mut names = Vec::new();
        let mut result = Vec::new();
        for key in keys {
            let row = self.find(key)?;
            if !unique.insert(row.pid) || row.reason.is_some() {
                return Err("ineligible selection".into());
            }
            let Some(h) = handle(row.pid, false) else {
                result.push(Outcome {
                    pid: row.pid,
                    status: "unavailable",
                });
                continue;
            };
            if birth(h.0).map(|t| t.to_string()).as_ref() != Some(&row.birth)
                || image(h.0).as_ref() != row.path.as_ref()
                || Guard::read(&parents()?)?
                    .reason(h.0, row.pid, row.path.as_deref().unwrap())
                    .is_some()
            {
                result.push(Outcome {
                    pid: row.pid,
                    status: "changed",
                });
                continue;
            }
            names.push(format!(
                "PID {} · {}",
                row.pid,
                row.path.as_deref().ok_or("unknown image")?
            ));
            rows.push(row);
        }
        if rows.is_empty() {
            return Ok(result);
        }
        if !live() || !confirm(&names.join("\n")) {
            if !result.is_empty() {
                result.extend(rows.iter().map(|r| Outcome {
                    pid: r.pid,
                    status: "cancelled",
                }));
            }
            return Ok(result);
        }
        if start.elapsed().as_secs() >= 60 {
            result.extend(rows.iter().map(|r| Outcome {
                pid: r.pid,
                status: "timeout",
            }));
            return Ok(result);
        }
        let conn = db(dir)?;
        for row in rows {
            let ready = || live() && start.elapsed().as_secs() < 60;
            let status = stop_one(&conn, row, ready).unwrap_or("unconfirmed");
            result.push(Outcome {
                pid: row.pid,
                status,
            });
        }
        Ok(result)
    }
}
fn stop_one(
    conn: &rusqlite::Connection,
    row: &Row,
    live: impl Fn() -> bool,
) -> Result<&'static str> {
    if !live() {
        return Ok("cancelled");
    }
    let Some(h) = handle(row.pid, true) else {
        return Ok("unavailable");
    };
    let verify = || -> Result<bool> {
        if unsafe { WaitForSingleObject(h.0, 0) } != WAIT_TIMEOUT
            || birth(h.0).map(|t| t.to_string()).as_ref() != Some(&row.birth)
        {
            return Ok(false);
        }
        let Some(current) = image(h.0) else {
            return Ok(false);
        };
        if row.path.as_ref() != Some(&current) {
            return Ok(false);
        }
        let map = parents()?;
        Ok(map.contains_key(&row.pid)
            && Guard::read(&map)?.reason(h.0, row.pid, &current).is_none())
    };
    if !verify()? {
        return Ok("changed");
    }
    let target = fingerprint(row)?;
    conn.execute(
        "INSERT INTO stop_log(target,status) VALUES(?,'pending')",
        [target],
    )?;
    let id = conn.last_insert_rowid();
    // The same retained process handle is used for both rechecks, the
    // individual stop and the exit wait. Never look up or stop descendants.
    let status = if !verify()? || !live() {
        "changed"
    } else if unsafe { TerminateProcess(h.0, 1) } == 0 {
        "unconfirmed"
    } else if unsafe { WaitForSingleObject(h.0, 3000) } == WAIT_OBJECT_0 {
        "exited"
    } else {
        "unconfirmed"
    };
    conn.execute(
        "UPDATE stop_log SET status=? WHERE id=? AND target=? AND status='pending'",
        params![status, id, target],
    )?;
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };
    #[test]
    #[ignore = "child only"]
    fn background_fixture() {
        if let Ok(expected) =
            crate::names::env_var("WUMODE_FIXTURE_REOPEN", "WITCHUP_FIXTURE_REOPEN")
        {
            let dir = std::env::current_dir().unwrap();
            assert!(
                dir.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("witchup-process-test-")
            );
            let report = snapshot(&dir, || true).unwrap();
            let host = report
                .rows
                .iter()
                .find(|r| r.pid == std::process::id())
                .unwrap();
            assert_eq!(host.reason, Some("host"));
            assert_eq!(host.known, expected == "yes");
            return;
        }
        if crate::names::env_var_os("WUMODE_FIXTURE_PARENT", "WITCHUP_FIXTURE_PARENT").is_some() {
            // The test host owns the stdin writer. Its EOF releases the descendant
            // even if an assertion fails after the middle process has exited.
            let status = Command::new(std::env::current_exe().unwrap())
                .env_remove("WUMODE_FIXTURE_PARENT")
                .creation_flags(0x08000000)
                .args([
                    "--ignored",
                    "--exact",
                    "processes::action::tests::background_fixture",
                ])
                .stdin(Stdio::inherit())
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        let mut s = String::new();
        std::io::stdin().read_line(&mut s).unwrap();
    }
    #[test]
    #[ignore = "explicit local process snapshot and disposable child"]
    fn selected_child_only() -> Result<()> {
        let d = tempfile::Builder::new()
            .prefix("witchup-process-test-")
            .tempdir()?;
        let reopen = |expected: &str| -> Result<()> {
            let status = Command::new(std::env::current_exe()?)
                .current_dir(d.path())
                .env_clear()
                .env("SystemRoot", std::env::var_os("SystemRoot").unwrap())
                .env("WUMODE_FIXTURE_REOPEN", expected)
                .creation_flags(0x08000000)
                .args([
                    "--ignored",
                    "--exact",
                    "processes::action::tests::background_fixture",
                ])
                .status()?;
            assert!(status.success());
            Ok(())
        };
        let path = d.path().join("Local Fixture.exe");
        std::fs::copy(std::env::current_exe()?, &path)?;
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let mut child = Command::new(&path)
            .env_clear()
            .env("WUMODE_FIXTURE_PARENT", "1")
            .env("SystemRoot", std::env::var_os("SystemRoot").unwrap())
            .args([
                "--ignored",
                "--exact",
                "processes::action::tests::background_fixture",
            ])
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()?;
        let pid = child.id();
        let dir = d.path();
        let deadline = Instant::now() + std::time::Duration::from_secs(8);
        let (mut snap, descendant) = loop {
            let view = snapshot(dir, || true)?;
            if let Some(row) = view
                .rows
                .iter()
                .find(|r| r.parent == Some(pid) && r.name == "Local Fixture.exe")
            {
                let key = Selection {
                    pid: row.pid,
                    birth: row.birth.clone(),
                };
                break (view, key);
            }
            assert!(Instant::now() < deadline, "test descendant did not start");
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        let me = snap
            .rows
            .iter()
            .find(|r| r.pid == std::process::id())
            .unwrap();
        assert_eq!(me.reason, Some("host"));
        assert!(me.ports.contains(&port));
        let birth_of_host = me.birth.clone();
        let denied = Selection {
            pid: me.pid,
            birth: me.birth.clone(),
        };
        assert!(snap.known(dir, &denied, true, |_| true)?);
        reopen("yes")?;
        let fresh = snapshot(dir, || true)?;
        assert!(fresh.find(&denied)?.known);
        assert!(
            fresh
                .stop(
                    dir,
                    std::slice::from_ref(&denied),
                    || true,
                    |_| panic!("marked host")
                )
                .is_err()
        );
        assert!(fresh.known(dir, &denied, false, |_| true)?);
        reopen("no")?;
        assert!(
            snap.stop(dir, &[denied], || true, |_| panic!("host"))
                .is_err()
        );
        let index = snap.rows.iter().position(|r| r.pid == pid).unwrap();
        assert_eq!(snap.rows[index].parent, Some(std::process::id()));
        assert_eq!(snap.rows[index].reason, None);
        let key = Selection {
            pid,
            birth: snap.rows[index].birth.clone(),
        };
        let one = std::slice::from_ref(&key);
        assert!(
            snap.stop(
                dir,
                &vec![key.clone(); 11],
                || true,
                |_| panic!("over limit")
            )
            .is_err()
        );
        assert!(
            snap.stop(
                dir,
                &[key.clone(), key.clone()],
                || true,
                |_| panic!("duplicate")
            )
            .is_err()
        );
        assert!(snap.stop(dir, one, || true, |_| false)?.is_empty());
        assert!(snap.known(dir, &key, true, |_| true)?);
        let marked = snapshot(dir, || true)?;
        assert!(marked.find(&key)?.known);
        assert!(marked.known(dir, &key, false, |_| true)?);
        assert!(!snapshot(dir, || true)?.find(&key)?.known);
        snap.rows[index].birth = "1".to_string();
        let stale = Selection {
            pid,
            birth: "1".to_string(),
        };
        assert_eq!(
            snap.stop(dir, &[stale], || true, |_| true)?[0].status,
            "changed"
        );
        assert!(child.try_wait()?.is_none());
        let result = marked.stop(dir, one, || true, |text| text.contains("Local Fixture.exe"))?;
        assert_eq!(result[0].status, "exited");
        assert!(child.try_wait()?.is_some());
        let after = snapshot(dir, || true)?;
        assert!(after.find(&key).is_err());
        assert_eq!(after.history[0].status, "exited");
        assert_eq!(after.history[0].matching_pid, None);
        let orphan = after.find(&descendant)?;
        assert_eq!(orphan.parent, None);
        assert!(!orphan.known);
        assert!(orphan.ports.is_empty());
        assert!(
            after
                .find(&Selection {
                    pid: std::process::id(),
                    birth: birth_of_host
                })?
                .ports
                .contains(&port)
        );
        drop(child.stdin.take());
        let deadline = Instant::now() + std::time::Duration::from_secs(8);
        while snapshot(dir, || true)?.find(&descendant).is_ok() {
            assert!(Instant::now() < deadline, "stdin EOF did not release child");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(
            db(dir)?.query_row(
                "SELECT count(*) FROM stop_log WHERE status='exited'",
                [],
                |r| r.get::<_, usize>(0)
            )?,
            1
        );
        Ok(())
    }
}

// Only query the version resource of the selected local image. No command line or path leaves the host.
fn version_labels(path: &str) -> serde_json::Value {
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, GetDriveTypeW
    };
    let mut labels = serde_json::Map::new();
    let bytes = path.as_bytes();
    if bytes.len() < 4 || !bytes[0].is_ascii_alphabetic() || &bytes[1..3] != b":\\" {
        return labels.into();
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let file = wide(path);
    unsafe {
        if GetDriveTypeW(wide(&path[..3]).as_ptr()) != 3 {return labels.into();}
        let n = GetFileVersionInfoSizeW(file.as_ptr(), null_mut());
        if n == 0 || n > 4 * 1024 * 1024 {return labels.into();}
        let mut buf = vec![0u32; (n as usize).div_ceil(4)];
        if GetFileVersionInfoW(file.as_ptr(), 0, n, buf.as_mut_ptr().cast()) == 0 {
            return labels.into();
        }
        let query = |key: &str, unit: usize| -> Option<&[u16]> {
            let mut ptr = null_mut();
            let mut len = 0;
            if VerQueryValueW(buf.as_ptr().cast(),wide(key).as_ptr(),&mut ptr,&mut len)==0 || ptr.is_null() {
                return None;
            }
            let start=(ptr as usize).checked_sub(buf.as_ptr() as usize)?;
            let size=(len as usize).checked_mul(unit)?;
            if start % 2 != 0 || size % 2 != 0 || start.checked_add(size)? > n as usize {return None;}
            Some(std::slice::from_raw_parts(ptr.cast::<u16>(),size/2))
        };
        let mut codes=vec![];
        if let Some(t)=query(r"\VarFileInfo\Translation",1){
            for pair in t.chunks_exact(2).take(4){codes.push(format!("{:04x}{:04x}",pair[0],pair[1]));}
        }
        codes.extend(["040904b0".into(),"040904e4".into()]);
        for field in ["ProductName","CompanyName","FileDescription"] {
            for code in &codes {
                let Some(raw)=query(&format!(r"\StringFileInfo\{code}\{field}"),2) else {continue};
                let Ok(value)=String::from_utf16(raw) else {continue};
                let text=value.trim_end_matches('\0').trim();
                if text.is_empty() || text.chars().count()>120 || text.chars().any(|c|c.is_control() || matches!(c,'/'|'\\'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')) {continue}
                labels.insert(field.into(),text.into());
                break;
            }
        }
    }
    labels.into()
}

#[test]
fn reads_only_version_labels_for_local_image(){
    let path=std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\notepad.exe");
    let labels=version_labels(path.to_str().unwrap());
    assert!(labels["CompanyName"].is_string());
    assert!(labels.as_object().unwrap().len()<=3);
    assert_eq!(version_labels(r"\\server\share\file.exe"),serde_json::json!({}));
}
