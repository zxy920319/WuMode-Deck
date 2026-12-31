//! A separate TMP per delegated turn. Prompt files and overlays stay in the
//! adapter's original short-lived private directory. Only an ended lease can
//! nominate registered files for cleanup within their own retention policy.
use super::*;
use std::io::Write;
#[path = "task_resources.rs"]
pub(crate) mod tasks;
pub(super) const PREFIX: &str = "wumode-turn-";
const RECEIPT: &str = ".ended";
const ACTIVE: &str = ".active";
pub(crate) struct TurnTemp {
    dir: PathBuf,
    lock: Option<File>,
    id: [u32; 3],
    owner: Option<tasks::Registration>,
}
impl TurnTemp {
    pub(crate) fn new() -> crate::Result<Self> {
        let local = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("缺少本机目录")?);
        Self::create(&local.join("Temp"))
    }
    fn create(base: &Path) -> crate::Result<Self> {
        let _pins = crate::scan::local_directory(base)?;
        let tmp = tempfile::Builder::new().prefix(PREFIX).tempdir_in(base)?;
        let id = key(tmp.path())?;
        let lock = File::options()
            .create_new(true)
            .write(true)
            .share_mode(0)
            .open(tmp.path().join(ACTIVE))?;
        Ok(Self {
            // Missing provenance must leave a manual-only directory, not block the turn.
            owner: tasks::register(tmp.path(), id).ok().flatten(),
            dir: tmp.keep(),
            lock: Some(lock),
            id,
        })
    }
    pub(crate) fn path(&self) -> &Path {
        &self.dir
    }
    pub(crate) fn environment(&self, env: &mut BTreeMap<String, String>) {
        let Some(owner) = &self.owner else { return };
        // These are destinations for explicitly disposable outputs, not the
        // working tree or a blanket policy for the whole TMP directory.
        env.insert(
            "WUMODE_TEST_DIR".into(),
            display(&self.dir.join("disposable")),
        );
        env.insert(
            "WUMODE_EVIDENCE_DIR".into(),
            display(&self.dir.join("evidence")),
        );
        // The Go tool's action key includes compiler, platform, flags and
        // inputs. Never share final binaries or mutable Cargo target trees.
        if let Some(path) = owner.record["shared"][0]["path"].as_str() {
            env.entry("GOCACHE".to_owned())
                .or_insert_with(|| path.to_owned());
        }
    }
    fn finish(&mut self) -> crate::Result<()> {
        let _pins = crate::scan::local_directory(&self.dir)?;
        if key(&self.dir)? != self.id {
            return Err("目录已变化".into());
        }
        let active = self.dir.join(ACTIVE);
        let lock = self.lock.take().ok_or("租约失效")?;
        let lock_id = identity(&lock)?;
        drop(lock);
        let h = file(&active, true)?;
        if identity(&h)? != lock_id {
            return Err("租约失效".into());
        }
        rust_cache::unlink(vec![h], &|| true)?;
        if fs::read_dir(&self.dir)?.next().is_none() {
            drop(_pins);
            let dir = file(&self.dir, true)?;
            if identity(&dir)? == self.id {
                rust_cache::unlink(vec![dir], &|| true)?;
            }
            if let Some(owner) = &mut self.owner {
                owner.finish(&self.dir, true)?
            }
            return Ok(());
        }
        let ids = outputs(&self.dir, &|| true)?;
        let data = local_data(SECRET, &serde_json::to_vec(&(self.id, ids))?, true)?;
        let mut f = File::options()
            .write(true)
            .create_new(true)
            .open(self.dir.join(RECEIPT))?;
        f.write_all(&data)?;
        f.sync_all()?;
        drop(f);
        if let Some(owner) = &mut self.owner {
            owner.finish(&self.dir, false)?;
            drop(_pins);
            // The currently running checkout is never a cleanup target.
            let _ = tasks::on_end(owner);
        }
        Ok(())
    }
}
impl Drop for TurnTemp {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = self.finish();
        }
    }
}

fn cache(p: &Path) -> bool {
    let parent = p.parent().map(name).unwrap_or_default();
    let n = name(p);
    (parent == "__pycache__" && n.contains(".cpython-") && n.ends_with(".pyc"))
        || (parent.starts_with("rustc") && n == "lib.rmeta")
}
fn outputs(dir: &Path, live: &impl Fn() -> bool) -> crate::Result<BTreeMap<String, String>> {
    let inv = inventory(dir, live)?;
    let mut registered = BTreeMap::new();
    for p in inv.files.into_iter().filter(|p| cache(p)) {
        if !live() {
            return Err("已暂停".into());
        }
        let f = crate::scan::open(&p, false)?;
        registered.insert(
            hash(&json!(p.strip_prefix(dir)?)),
            hash(&json!([unique_id(&f)?, checksum(&f)?])),
        );
    }
    Ok(registered)
}
fn ended(plan: &mut Plan, dir: &Path) -> crate::Result<BTreeMap<String, String>> {
    if !name(dir).starts_with(PREFIX) || dir.join(ACTIVE).try_exists()? {
        return Err("任务进行中或中断，保留".into());
    }
    let receipt = read_bytes(plan.retain(&dir.join(RECEIPT))?, 131072)?;
    let (id, ids): ([u32; 3], BTreeMap<String, String>) =
        serde_json::from_slice(&local_data(SECRET, &receipt, false)?)?;
    if key(dir)? != id {
        return Err("目录身份未知".into());
    }
    plan.evidence = json!(hash(&json!(receipt)));
    Ok(ids)
}
pub(super) fn collect(
    plan: &mut Plan,
    dir: &Path,
    commit: bool,
    live: &impl Fn() -> bool,
) -> crate::Result<()> {
    let ids = ended(plan, dir)?;
    let inv = inventory(dir, live)?;
    for p in inv.files.into_iter().filter(|p| cache(p)) {
        if !live() {
            return Err("已暂停".into());
        }
        let Some(saved) = ids.get(&hash(&json!(p.strip_prefix(dir)?))) else {
            continue;
        };
        plan.pin(p.parent().ok_or("目录失效")?)?;
        let id = plan.bind_file(&p, commit, false, true)?;
        if &hash(&json!([id, checksum(plan.handles.last().unwrap())?])) != saved {
            return Err("登记的缓存已变化，保留".into());
        }
    }
    plan.detail = "仅清理本次结束时登记的编译缓存，保留交付与诊断文件".into();
    Ok(())
}
pub(super) fn observe(
    state: &Path,
    local: &Path,
    live: &impl Fn() -> bool,
) -> crate::Result<Vec<Value>> {
    let mut c = db(state)?;
    let mut result = vec![];
    let old = load(&c, "tempGrowth")?.pop().unwrap_or_default();
    let mut next = json!({});
    for dir in children(&local.join("Temp")) {
        let n = name(&dir).to_ascii_lowercase();
        if ![
            PREFIX,
            "agent-",
            "codex-",
            "claude-",
            "gemini-",
            "opencode-",
            "dsh-",
        ]
        .iter()
        .any(|prefix| n.starts_with(prefix))
        {
            continue;
        }
        if !live() {
            return Err("已暂停".into());
        }
        let status = if n.starts_with(PREFIX) {
            if ended(&mut Plan::default(), &dir).is_ok() {
                "任务已结束"
            } else if dir.join(ACTIVE).exists() && File::open(dir.join(ACTIVE)).is_err() {
                "占用中，保留"
            } else {
                "中断或回执未知，保留"
            }
        } else {
            "外部目录，归属未知"
        };
        let Ok(id) = key(&dir) else { continue };
        let k = hash(&json!([id, n]));
        let bytes = inspect_tree(&dir, live, true).ok().map(|inv| inv.bytes);
        let delta = bytes
            .zip(old[&k].as_u64())
            .map(|(a, b)| a as i64 - b as i64);
        if let Some(size) = bytes {
            next[&k] = json!(size)
        }
        let owner = tasks::owner(&c, &dir, id)?;
        result.push(json!({"path":display(&dir),"status":status,"bytes":bytes,"delta":delta,"project":owner["project"],"ticket":owner["ticket"],"run":owner["run"]}));
    }
    if !live() {
        return Err("已暂停".into());
    }
    let tx = c.transaction()?;
    save(&tx, "tempGrowth", &next)?;
    tx.commit()?;
    Ok(result)
}

#[test]
fn appdata_turn_only_reclaims_registered_outputs_and_rechecks_after_interruption()
-> crate::Result<()> {
    let tmp = tempfile::tempdir()?;
    let local = real(tmp.path())?;
    let root = local.join("Temp");
    let state = local.join("state");
    fs::create_dir(&root)?;
    fs::create_dir(&state)?;
    let task = TurnTemp::create(&root)?;
    let dir = task.path().to_owned();
    let t = Target {
        kind: Type::Agent,
        path: dir.clone(),
    };
    let run = |commit| prepare_in(&state, &local, &t, commit, &|| true);
    let cache = dir.join("__pycache__");
    fs::create_dir(&cache)?;
    let pyc = cache.join("a.cpython-313.pyc");
    fs::write(&pyc, vec![2; 8192])?;
    for f in ["delivery.exe", "diagnostic.log"] {
        fs::write(dir.join(f), "keep")?
    }
    assert!(run(true).is_err());
    drop(task);
    fs::write(cache.join("later.cpython-313.pyc"), "keep")?;
    assert_eq!(run(false)?.files, vec![pyc.clone()]);
    assert!(apply(&t, run(true)?, &|| false).is_err());
    apply(&t, run(true)?, &|| true)?;
    assert!(
        !pyc.exists() && dir.join("delivery.exe").exists() && dir.join("diagnostic.log").exists()
    );
    assert!(run(false)?.files.is_empty());
    let external = root.join("agent-x");
    fs::create_dir(&external)?;
    fs::write(external.join("log"), "a")?;
    observe(&state, &local, &|| true)?;
    fs::write(external.join("log"), "abc")?;
    let rows = observe(&state, &local, &|| true)?;
    assert!(
        rows.iter()
            .any(|r| r["delta"] == 2 && r["status"] == "外部目录，归属未知")
    );
    let orphan = root.join("wumode-turn-orphan");
    fs::create_dir(&orphan)?;
    fs::write(orphan.join(ACTIVE), "")?;
    assert!(
        observe(&state, &local, &|| true)?
            .iter()
            .any(|r| r["status"] == "中断或回执未知，保留")
    );
    Ok(())
}
