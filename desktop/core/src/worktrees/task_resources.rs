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
            let known = matches!(kind, "一次性测试输出" | "测试日志和截图" | RUST | PYTHON);
            files.push(json!({"kind":kind,"relative":rel,"identity":identity(&f)?,"bytes":f.metadata()?.len(),
 "checksum":if known{Some(checksum(&f)?)}else{None}}));
        }
        self.record["files"] = json!(files);
        self.record["ended"] = json!(projects::now());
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
