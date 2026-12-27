//! Superseded WiX staging folders. A matching digest is only the final check:
//! require a versioned build record, two newer retained releases and an
//! independent, identical executable in a retained installation kit.
use super::*;

pub(super) fn still_retired(dir: &Path) -> crate::Result<()> {
    for p in entries(dir)? {
        if has_ext(&p, "msi")
            || matches!(
                name(&p).to_ascii_lowercase().as_str(),
                "current.json"
                    | "previous.json"
                    | ".keep"
                    | ".active"
                    | "install.lock"
                    | "rollback.json"
            )
        {
            return Err("构建目录用途已变化".into());
        }
    }
    Ok(())
}

fn older(path: &Path, product: &str, arch: &str, rollback: Version) -> Option<Version> {
    let text = name(path)
        .strip_prefix(&format!("{}-", product.replace(' ', "-")))?
        .strip_suffix(&format!("-{arch}.wixpdb"))?;
    let v: Version = text
        .split('.')
        .map(|s| s.parse().ok())
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()?;
    (v < rollback && label(v) == text).then_some(v)
}

pub(super) fn duplicates(
    repo: &Path,
    base: &Path,
    roots: &[PathBuf],
    packages: &[Release],
    focus: Option<&Path>,
    live: &impl Fn() -> bool,
) -> crate::Result<Vec<Plan>> {
    let mut plans = vec![];
    if name(base) != "target" || packages.is_empty() {
        return Ok(plans);
    }
    let _pins = crate::scan::local_directory(base)?;
    for dir in entries(base)?
        .into_iter()
        .filter(|d| stage(d) && focus.is_none_or(|f| d == f))
    {
        if !live() {
            return Err("已暂停".into());
        }
        if roots.iter().any(|r| norm(r).starts_with(norm(&dir))) {
            continue;
        }
        let Ok(_pins) = crate::scan::local_directory(&dir) else {
            continue;
        };
        if still_retired(&dir).is_err() || dir.join(".git").try_exists().unwrap_or(true) {
            continue;
        }
        let files = entries(&dir)?;
        let markers = files
            .iter()
            .filter(|p| has_ext(p, "wixpdb"))
            .collect::<Vec<_>>();
        let [marker] = markers.as_slice() else {
            continue;
        };
        let Ok(proof) = open(marker, false).and_then(|f| stamp(&f)) else {
            continue;
        };
        let mut claimed = BTreeSet::new();
        for kept in packages.iter().filter(|r| r.single) {
            let (product, _, arch) = &kept.package.family;
            let versions = latest(
                packages
                    .iter()
                    .filter(|p| p.package.family == kept.package.family)
                    .map(|p| p.package.version),
            );
            let [current, rollback] = versions.as_slice() else {
                continue;
            };
            if kept.package.version != *current {
                continue;
            }
            let Some(old) = older(marker, product, arch, *rollback) else {
                continue;
            };
            let Some(previous) = packages.iter().find(|r| {
                r.package.family == kept.package.family && r.package.version == *rollback
            }) else {
                continue;
            };
            if rust_cache::git_clean(repo, &dir, roots, false).is_err() {
                continue;
            }
            let active = kept.path.parent().ok_or("目录失效")?;
            let _keep = crate::scan::local_directory(active)?;
            for path in files
                .iter()
                .filter(|p| has_ext(p, "exe") && !claimed.contains(*p))
                .cloned()
                .collect::<Vec<_>>()
            {
                if !live() {
                    return Err("已暂停".into());
                }
                let keep = active.join(name(&path));
                let Ok(candidate) = open(&path, false).and_then(|f| stamp(&f)) else {
                    continue;
                };
                let Ok(retained) = open(&keep, false).and_then(|f| stamp(&f)) else {
                    continue;
                };
                if retained.id == candidate.id
                    || retained.len != candidate.len
                    || retained.digest != candidate.digest
                {
                    continue;
                }
                let evidence = List::from([
                    ((*marker).clone(), proof.clone()),
                    (kept.path.clone(), kept.stamp.clone()),
                    (previous.path.clone(), previous.stamp.clone()),
                    (keep.clone(), retained),
                ]);
                let id = key(&dir)?;
                let token = hash(&json!([
                    "obsolete",
                    key(repo)?,
                    id,
                    path,
                    candidate,
                    evidence
                ]));
                let row = json!({"kind":KIND,"artifact":true,"duplicateProgram":true,"manualOnly":true,"path":display(&dir),"repo":display(repo),"branch":name(&dir),"head":"","target":"","eligible":true,"pending":false,"key":id,"token":token,"releaseFiles":[name(&path)],"reason":format!("旧构建 {} · 保留相同程序 {}",label(old),display(&keep)),"facts":{"files":1,"selectedFiles":1,"bytes":candidate.len,"estimate":candidate.allocated,"types":[]}});
                claimed.insert(path.clone());
                plans.push(Plan {
                    row,
                    remove: List::from([(path, candidate)]),
                    keep: evidence,
                });
            }
        }
    }
    Ok(plans)
}

#[test]
fn obsolete_only_selected_independent_program_in_retired_stage() -> crate::Result<()> {
    let temp = tempfile::tempdir()?;
    let repo = temp.path().join("repo");
    let state = temp.path().join("state");
    fs::create_dir(&state)?;
    fs::create_dir(&repo)?;
    git(&repo, &["init", "-b", "main"])?;
    git(
        &repo,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "init",
        ],
    )?;
    let repo = real(&repo)?;
    let base = repo.join("target");
    for v in ["1.0.2", "1.0.3"] {
        let dir = base.join(format!("rc-{v}"));
        fs::create_dir_all(&dir)?;
        msi::fixture(&dir.join(format!("Demo-{v}-x64.msi")), v);
    }
    let active = base.join("rc-1.0.3");
    let old = base.join("rc-old");
    fs::create_dir(&old)?;
    let program = old.join("demo.exe");
    let keep = active.join("demo.exe");
    for p in [&program, &keep] {
        fs::write(p, vec![42; 8192])?;
    }
    let scan = || {
        preview(
            &repo,
            &base,
            std::slice::from_ref(&repo),
            &mut vec![],
            &|| true,
        )
    };
    assert!(scan()?.is_empty());
    fs::write(old.join("Demo-1.0.1-x64.wixpdb"), "build")?;
    fs::hard_link(&keep, old.join("alias.exe"))?;
    assert!(scan()?.is_empty());
    fs::remove_file(old.join("alias.exe"))?;
    let row = scan()?.remove(0);
    let clean = |r: &Value| cleanup_task(true, || selected_scoped(&state, r, &repo, &|| true));
    fs::write(old.join(".active"), "")?;
    assert!(clean(&row).is_err());
    fs::remove_file(old.join(".active"))?;
    fs::write(&program, "changed")?;
    assert!(clean(&row).is_err());
    fs::write(&program, vec![42; 8192])?;
    let row = scan()?.remove(0);
    let lock = File::open(&program)?;
    assert!(clean(&row).is_err());
    drop(lock);
    clean(&row)?;
    assert!(scan()?.is_empty() && !program.exists() && keep.exists());
    Ok(())
}
