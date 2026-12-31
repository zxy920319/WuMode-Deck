//! Ownership metadata for the synchronous development adapters. Tool prompts
//! and subprocesses cannot choose the owner or the path to be reclaimed.
use super::*;
use std::cell::RefCell;
#[derive(Clone)]
struct Owner {
    state: PathBuf,
    checkout: PathBuf,
    project: String,
    ticket: String,
    run: String,
}
thread_local! {static OWNER:RefCell<Option<Owner>>=const{RefCell::new(None)};}
pub(crate) struct Scope(Option<Owner>, std::marker::PhantomData<std::rc::Rc<()>>);
impl Drop for Scope {
    fn drop(&mut self) {
        OWNER.replace(self.0.take());
    }
}
pub(crate) fn scope(
    state: &Path,
    checkout: &Path,
    project: &str,
    ticket: &str,
    run: &str,
) -> Scope {
    Scope(
        OWNER.replace(Some(Owner {
            state: state.into(),
            checkout: checkout.into(),
            project: project.into(),
            ticket: ticket.into(),
            run: run.into(),
        })),
        std::marker::PhantomData,
    )
}
pub(super) struct Registration {
    pub state: PathBuf,
    pub record: Value,
}
fn record_id(dir: &Path, id: [u32; 3]) -> String {
    format!("scratch:{}", hash(&json!([norm(dir), id])))
}
fn kind(p: &Path) -> &'static str {
    let first = p.iter().next().and_then(|s| s.to_str()).unwrap_or("");
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match (first, ext.as_str()) {
        (_, "msi" | "msix" | "exe" | "zip" | "tar" | "7z" | "appx") => "发布包",
        ("evidence", "log" | "png" | "jpg" | "webp") => "测试日志和截图",
        ("disposable", "tmp" | "pyc" | "rmeta" | "obj" | "o" | "test") => "一次性测试输出",
        _ if cache(p) => {
            if ext == "pyc" {
                PYTHON
            } else {
                RUST
            }
        }
        _ => "个人或未知文件",
    }
}
pub(super) fn register(dir: &Path, id: [u32; 3]) -> crate::Result<Option<Registration>> {
    let Some(owner) = OWNER.with_borrow(Clone::clone) else {
        return Ok(None);
    };
    // Serialize the start of shared-cache use with the existing manual remover.
    let _registration = MUTATION.lock().map_err(|_| "工作区正忙")?;
    let state = owner.state;
    let checkout = checked_dir(&owner.checkout)?;
    let common = checked_dir(Path::new(&git(
        &checkout,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?))?;
    let common_id = key(&common)?;
    let group = hash(&json!([norm(&common), common_id]));
    let local = dir.parent().and_then(Path::parent).ok_or("临时目录未知")?;
    let c = db(&state)?;
    let policy = load(&c, &format!("limits:{group}"))?
        .pop()
        .unwrap_or_default();
    let mut shared = vec![];
    for idx in [0, 1] {
        let (tool, rel, _) = tools::TOOLS[idx];
        let path = local.join(rel);
        shared.push(json!({"kind":"共享缓存","tool":tool,"path":path,"key":hash(&json!(norm(&path))),"budget":tools::policy(&state,idx)?}));
    }
    let record = json!({"id":record_id(dir,id),"project":owner.project,"ticket":owner.ticket,"run":owner.run,
 "checkout":checkout,"checkoutId":key(&checkout)?,"common":common,"identity":common_id,"group":group,
 "path":dir,"key":id,"started":projects::now(),"policy":policy,"shared":shared,
 "resources":[{"kind":"工作树","path":checkout,"retention":"合并与占用核验"},
 {"kind":"一次性测试输出","path":dir.join("disposable"),"retention":"按授权完工回收"},
 {"kind":"测试日志和截图","path":dir.join("evidence"),"retention":"按项目留存"},
 {"kind":"发布包","retention":"保留"},{"kind":"个人或未知文件","retention":"保留"}]});
    save(&c, record["id"].as_str().ok_or("清单编号未知")?, &record)?;
    Ok(Some(Registration { state, record }))
}
impl Registration {
    pub(super) fn finish(&mut self, dir: &Path, empty: bool) -> crate::Result<()> {
        let c = db(&self.state)?;
        let id = self.record["id"].as_str().ok_or("清单编号未知")?.to_owned();
        if empty {
            c.execute("DELETE FROM tree_review WHERE k=?", [id])?;
            return Ok(());
        }
        let mut files = vec![];
        for path in inventory(dir, &|| true)?.files {
            let rel = path.strip_prefix(dir)?;
            if rel == Path::new(RECEIPT) {
                continue;
            }
            let kind = kind(rel);
            let f = crate::scan::open(&path, false)?;
            let known = matches!(kind, TEST | EVIDENCE);
            files.push(json!({"kind":kind,"relative":rel,"identity":identity(&f)?,"bytes":f.metadata()?.len(),"written":f.metadata()?.last_write_time(),
 "checksum":if known{Some(checksum(&f)?)}else{None}}));
        }
        self.record["files"] = json!(files);
        self.record["ended"] = json!(projects::now());
        self.record["receipt"] = json!(key(&dir.join(RECEIPT))?);
        save(&c, &id, &self.record)?;
        Ok(())
    }
}
pub(super) fn owner(c: &rusqlite::Connection, dir: &Path, id: [u32; 3]) -> crate::Result<Value> {
    Ok(load(c, &record_id(dir, id))?.pop().unwrap_or_default())
}
#[test]
fn task_resource_restart() -> crate::Result<()> {
    let t = tempfile::tempdir()?;
    let state = t.path().join("state");
    let repo = t.path().join("repo");
    let base = t.path().join("Temp");
    for p in [&state, &repo, &base] {
        fs::create_dir(p)?
    }
    git(&repo, &["init", "-q"])?;
    let _owner = scope(&state, &repo, "project", "ticket", "run-a");
    let a = TurnTemp::create(&base)?;
    let path = a.path().to_owned();
    let id = a.id;
    let _other = scope(&state, &repo, "project", "ticket2", "run-b");
    let b = TurnTemp::create(&base)?;
    let first = owner(&db(&state)?, &path, id)?;
    assert_eq!(first["ticket"], "ticket");
    assert_eq!(
        first["shared"],
        owner(&db(&state)?, b.path(), b.id)?["shared"]
    );
    assert_ne!(a.path(), b.path());
    for name in [
        "disposable/a.tmp",
        "evidence/test.png",
        "release.msi",
        "personal.txt",
    ] {
        let p = path.join(name);
        fs::create_dir_all(p.parent().unwrap())?;
        fs::write(p, "fixture")?;
    }
    drop(a);
    let saved = owner(&db(&state)?, &path, id)?;
    let files = saved["files"].as_array().ok_or("清单失效")?;
    for k in [
        "一次性测试输出",
        "测试日志和截图",
        "发布包",
        "个人或未知文件",
    ] {
        assert!(files.iter().any(|r| r["kind"] == k), "{saved}");
    }
    assert!(saved["ended"].is_number() && owner(&db(&state)?, b.path(), b.id)?["ended"].is_null());
    assert!(owner(&db(&state)?, &path, [0; 3])?.is_null());
    Ok(())
}

// The policy on creation is an upper bound. Re-read the current policy and
// project identity at retirement, including after a restart or revocation.
fn text<'a>(v: &'a Value, k: &str) -> crate::Result<&'a str> {
    v[k].as_str().ok_or_else(|| "登记不完整".into())
}
fn authorized(v: &Value) -> Option<projects::policy::Settings> {
    let l = serde_json::from_value::<projects::policy::Settings>(v.clone()).ok()?;
    (l.automatic && l.valid()).then_some(l)
}
fn contains(l: &projects::policy::Settings, k: &str) -> bool {
    l.types.iter().any(|s| s == k)
}
const TEST: &str = "一次性测试输出";
const EVIDENCE: &str = "测试日志和截图";

pub(crate) fn shared_busy(state: &Path, path: &Path) -> crate::Result<bool> {
    for row in load(&db(state)?, "scratch:")? {
        if row["ended"].is_number() {
            continue;
        }
        let dir = Path::new(text(&row, "path")?);
        if !overlap(dir, path)
            && !row["shared"].as_array().is_some_and(|s| {
                s.iter().any(|v| {
                    v["path"]
                        .as_str()
                        .is_some_and(|shared| overlap(Path::new(shared), path))
                })
            })
        {
            continue;
        }
        if dir.try_exists()?
            && dir.join(ACTIVE).try_exists()?
            && File::open(dir.join(ACTIVE)).is_err()
        {
            return Ok(true);
        }
    }
    Ok(false)
}
fn reclaim(
    state: &Path,
    r: &Value,
    at: u64,
    all: &[Value],
    live: &impl Fn() -> bool,
) -> crate::Result<usize> {
    let Some(initial) = authorized(&r["policy"]) else {
        return Ok(0);
    };
    let Some(end) = r["ended"].as_u64() else {
        return Ok(0);
    };
    let group = text(r, "group")?;
    let c = db(state)?;
    let lookup = || -> crate::Result<Value> {
        Ok(load(&c, &format!("limits:{group}"))?
            .pop()
            .unwrap_or_default())
    };
    let current = lookup()?;
    let Some(l) = authorized(&current) else {
        return Ok(0);
    };
    let dir = Path::new(text(r, "path")?);
    let common = Path::new(text(r, "common")?);
    let _common = crate::scan::local_directory(common)?;
    if json!(key(common)?) != r["identity"] || !dir.try_exists()? {
        return Ok(0);
    }
    let _guard = MUTATION.lock().map_err(|_| "清理中")?;
    let _pins = crate::scan::local_directory(dir)?;
    if json!(key(dir)?) != r["key"] || !live() {
        return Ok(0);
    }
    guard(state, dir)?;
    guard(state, common.parent().ok_or("项目未知")?)?;
    guard(state, Path::new(text(r, "checkout")?))?;
    let mut plan = Plan::default();
    let _sealed = ended(&mut plan, dir)?;
    if json!(key(&dir.join(RECEIPT))?) != r["receipt"] {
        return Err("完工回执已更换".into());
    }
    for item in r["files"].as_array().ok_or("文件清单未知")? {
        let k = text(item, "kind")?;
        if !matches!(k, TEST | EVIDENCE) || !contains(&l, k) || !contains(&initial, k) {
            continue;
        }
        if k != TEST {
            if at.saturating_sub(end) < l.hours.max(initial.hours) * 3600 {
                continue;
            }
            let later = all
                .iter()
                .filter(|v| {
                    v["group"] == group
                        && (v["ended"].as_u64().unwrap_or_default(), v["id"].as_str())
                            > (end, r["id"].as_str())
                        && v["files"]
                            .as_array()
                            .is_some_and(|files| files.iter().any(|f| f["kind"] == k))
                })
                .count();
            if later < (l.keep.max(initial.keep) as usize) {
                continue;
            }
        }
        let rel = Path::new(text(item, "relative")?);
        if !rel
            .components()
            .all(|p| matches!(p, std::path::Component::Normal(_)))
            || kind(rel) != k
        {
            continue;
        }
        let path = dir.join(rel);
        let parent = path.parent().ok_or("无效路径")?;
        if !parent.try_exists()? {
            continue;
        }
        plan.pin(parent)?;
        if !path.try_exists()? {
            continue;
        }
        let id = plan.bind_file(&path, true, false, true)?;
        let h = plan.handles.last().ok_or("文件不可用")?;
        if json!(id) != item["identity"]
            || json!(h.metadata()?.last_write_time()) != item["written"]
            || unique_id(h)? != id
            || checksum(h)? != text(item, "checksum")?
        {
            return Err("完工后内容已变更".into());
        }
    }
    if plan.files.is_empty() {
        return Ok(0);
    }
    plan.account()?;
    resources(state, dir, live)?;
    let count = plan.files.len();
    let active = || {
        live()
            && lookup().is_ok_and(|policy| policy == current)
            && matches!(dir.join(ACTIVE).try_exists(), Ok(false))
    };
    if !active() {
        return Ok(0);
    }
    let ledger = removals(state)?;
    let before = available(dir);
    let mut log = json!({"kind":"任务临时输出","path":display(dir),"repo":r["checkout"],"branch":"","branchDeleted":false,"branchReason":"已授权的完工回收","task":r["run"],"ticket":r["ticket"],"files":count,"estimate":plan.bytes,"freeBefore":before,"pending":true,"time":at,"bytes":0,"appData":true});
    let row = record(&ledger, &log, None)?;
    let result = apply(
        &Target {
            kind: Type::Agent,
            path: dir.into(),
        },
        plan,
        &active,
    );
    let after = available(dir);
    log["freeAfter"] = json!(after);
    log["freed"] = json!(before.zip(after).map(|(a, b)| b - a));
    match &result {
        Ok(bytes) => {
            log["pending"] = json!(false);
            log["bytes"] = json!(bytes);
        }
        Err(e) => log["reason"] = json!(e.to_string()),
    }
    record(&ledger, &log, Some(row))?;
    result?;
    // Only remove now-empty output containers. Unknown files keep the receipt.
    if active() {
        for sub in ["disposable", "evidence"] {
            let category = if sub == "disposable" { TEST } else { EVIDENCE };
            if !contains(&initial, category) || !contains(&l, category) {
                continue;
            }
            let p = dir.join(sub);
            if let Ok(h) = file(&p, true)
                && h.metadata()?.is_dir()
            {
                let _ = rust_cache::unlink(vec![h], &active);
            }
        }
        if fs::read_dir(dir)?
            .collect::<std::io::Result<Vec<_>>>()?
            .iter()
            .all(|e| e.file_name() == RECEIPT)
        {
            let receipt = file(&dir.join(RECEIPT), true)?;
            if json!(identity(&receipt)?) == r["receipt"] {
                rust_cache::unlink(vec![receipt], &active)?;
                drop(_pins);
                let h = file(dir, true)?;
                if json!(identity(&h)?) == r["key"] {
                    rust_cache::unlink(vec![h], &|| live())?;
                    c.execute("DELETE FROM tree_review WHERE k=?", [text(r, "id")?])?;
                }
            }
        }
    }
    Ok(count)
}

pub(crate) fn sweep(state: &Path, group: &str, live: &impl Fn() -> bool) -> crate::Result<usize> {
    let rows = load(&db(state)?, "scratch:")?;
    let mut count = 0;
    for r in rows
        .iter()
        .filter(|v| v["group"] == group && v["ended"].is_number())
    {
        if !live() {
            break;
        }
        count += reclaim(state, r, projects::now(), &rows, live).unwrap_or_default()
    }
    Ok(count)
}
#[test]
fn task_resource_ten_turns() -> crate::Result<()> {
    let t = tempfile::tempdir()?;
    let state = t.path().join("state");
    let repo = t.path().join("repo");
    let base = t.path().join("Temp");
    for p in [&state, &repo, &base] {
        fs::create_dir(p)?
    }
    git(&repo, &["init", "-q"])?;
    let common = checked_dir(&repo.join(".git"))?;
    let group = hash(&json!([norm(&common), key(&common)?]));
    let policy = json!({"automatic":true,"hours":24,"keep":0,"types":[TEST,EVIDENCE]});
    let c = db(&state)?;
    let k = format!("limits:{group}");
    save(&c, &k, &policy)?;
    let _owner = scope(&state, &repo, "project", "ticket", "parallel");
    let b = TurnTemp::create(&base)?;
    let keep = b.path().join("other.tmp");
    fs::write(&keep, "other")?;
    assert!(shared_busy(&state, &t.path().join("go-build"))?);
    let src = repo.join("library.go");
    fs::write(&src, "package sample\nfunc Add(x int) int { return x+1 }\n")?;
    let mut vars = BTreeMap::new();
    b.environment(&mut vars);
    let cache = PathBuf::from(&vars["GOCACHE"]);
    assert_eq!(cache, t.path().join("go-build"));
    let build = |target: &Path, variant: bool| -> crate::Result<_> {
        let mut cmd = std::process::Command::new("go");
        cmd.current_dir(&repo)
            .env("GOENV", "off")
            .env("GOTOOLCHAIN", "local")
            .env("GOPROXY", "off")
            .env("GOCACHE", &cache)
            .env("GOFLAGS", "")
            .args(["build", "-o"])
            .arg(target);
        if variant {
            cmd.arg("-gcflags=-N");
        }
        Ok(cmd.arg("library.go").spawn()?)
    };
    let other = base.join("parallel.a");
    let parallel = if env::var_os("DECK_GO_FIXTURE").is_some() {
        Some(build(&other, true)?)
    } else {
        None
    };
    let before = available(&base);
    for round in 0..10 {
        let _owner = scope(&state, &repo, "project", "ticket", &format!("run-{round}"));
        let a = TurnTemp::create(&base)?;
        let path = a.path().to_owned();
        let mut env = BTreeMap::new();
        a.environment(&mut env);
        let dir = PathBuf::from(&env["WUMODE_TEST_DIR"]);
        fs::create_dir_all(&dir)?;
        let out = dir.join("unit.o");
        if parallel.is_some() {
            assert!(build(&out, false)?.wait()?.success());
        } else {
            fs::write(&out, vec![2; 65536])?
        }
        drop(a);
        assert!(!path.exists(), "round {round}: {path:?}");
        assert_eq!(fs::read_to_string(&keep)?, "other");
    }
    if let Some(mut child) = parallel {
        assert!(child.wait()?.success() && other.is_file());
        assert!(build(&base.join("rebuilt.a"), false)?.wait()?.success())
    }
    assert_eq!(load(&c, "scratch:")?.len(), 1);
    // A real interrupted owner releases its OS lock, not the ended receipt.
    let mut interrupted = TurnTemp::create(&base)?;
    let interrupted_dir = interrupted.path().to_owned();
    fs::create_dir_all(interrupted_dir.join("disposable"))?;
    fs::write(interrupted_dir.join("disposable/hold.tmp"), "hold")?;
    drop(interrupted.lock.take());
    drop(interrupted);
    assert_eq!(sweep(&state, &group, &|| true)?, 0);
    assert!(interrupted_dir.join("disposable/hold.tmp").exists());
    eprintln!(
        "ten turns, zero completed scratch roots; volume before {before:?}, after {:?}",
        available(&base)
    );
    drop(b);
    assert!(!shared_busy(&state, &cache)?);
    let a = TurnTemp::create(&base)?;
    let dir = a.path().to_owned();
    fs::create_dir_all(dir.join("evidence"))?;
    let log = dir.join("evidence/result.log");
    fs::write(&log, "test")?;
    fs::write(dir.join("keep.msi"), "release")?;
    fs::write(dir.join("private.png"), "private")?;
    drop(a);
    let rows = load(&c, "scratch:")?;
    let row = rows
        .iter()
        .find(|r| r["path"] == json!(dir))
        .ok_or("missing")?;
    assert!(log.exists());
    let future = projects::now() + 2 * DAY;
    let run = || reclaim(&state, row, future, &rows, &|| true);
    let lock = File::options().read(true).share_mode(0).open(&log)?;
    assert!(run().is_err() && log.exists());
    drop(lock);
    c.execute("DELETE FROM tree_review WHERE k=?", [&k])?;
    assert_eq!(run()?, 0);
    assert!(log.exists());
    save(&c, &k, &policy)?;
    assert_eq!(run()?, 1);
    assert!(!log.exists() && dir.join("keep.msi").exists() && dir.join("private.png").exists());
    Ok(())
}
pub(super) fn on_end(owner: &Registration) -> crate::Result<()> {
    if authorized(&owner.record["policy"]).is_some_and(|p| contains(&p, TEST)) {
        reclaim(&owner.state, &owner.record, projects::now(), &[], &|| true)?;
    }
    Ok(())
}
