//! Only opt-in creates a hook. Upgrades may move an exact, existing registration.
//! Never change Codex trust or restore a manually removed hook.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use wumode_core::tools::onboarding::{Result, waza_catalog};

#[derive(Serialize, Deserialize)]
pub struct Registration {
    pub pipe: String,
    pub image: PathBuf,
}
impl Registration {
    fn rule(&self) -> Value {
        let command = format!(
            "\"{}\" prompt-submit hook {}",
            self.image.display(),
            self.pipe
        );
        json!({"hooks":[{"type":"command","command":command,"async":true,"timeout":3}]})
    }
}
fn hooks() -> Result<PathBuf> {
    let dir = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".codex")))
        .filter(|p| p.is_absolute() && p.is_dir())
        .ok_or("runtime")?;
    Ok(dir.join("hooks.json"))
}
fn bytes(path: &Path) -> Result<Vec<u8>> {
    match fs::read(path) {
        Ok(v) if !v.is_empty() => Ok(v),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        _ => Err("hooks"),
    }
}
fn document(raw: &[u8]) -> Result<Value> {
    if raw.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_slice(raw.strip_prefix(&[239, 187, 191]).unwrap_or(raw)).map_err(|_| "hooks")
}
fn save(path: &Path, old: &[u8], value: &impl Serialize) -> Result<()> {
    let mut tmp =
        tempfile::NamedTempFile::new_in(path.parent().ok_or("hooks")?).map_err(|_| "hooks")?;
    let data = serde_json::to_vec_pretty(value).map_err(|_| "hooks")?;
    tmp.write_all(&data).map_err(|_| "hooks")?;
    if bytes(path)? != old {
        return Err("changed");
    }
    tmp.persist(path).map_err(|_| "hooks")?;
    Ok(())
}
fn edit(path: &Path, reg: &Registration, enabled: bool) -> Result<()> {
    let old = bytes(path)?;
    let mut doc = document(&old)?;
    let rule = reg.rule();
    if !enabled && doc.pointer("/hooks/UserPromptSubmit").is_none() {
        return Ok(());
    }
    let list = doc
        .as_object_mut()
        .ok_or("hooks")?
        .entry("hooks")
        .or_insert(json!({}))
        .as_object_mut()
        .ok_or("hooks")?
        .entry("UserPromptSubmit")
        .or_insert(json!([]))
        .as_array_mut()
        .ok_or("hooks")?;
    if list.contains(&rule) == enabled {
        return Ok(());
    }
    if enabled {
        list.push(rule)
    } else {
        list.retain(|v| v != &rule)
    }
    save(path, &old, &doc)
}
fn record(dir: &Path) -> PathBuf {
    dir.join("waza-hook.json")
}
fn version(base: &Path, image: &Path) -> Option<[u32; 3]> {
    let install = image.parent()?.parent()?;
    if install.parent()? != base || image != install.join("cli/wumode.exe") {
        return None;
    }
    let parts = install.file_name()?.to_str()?.strip_prefix("WuMode ")?;
    parts
        .split('.')
        .map(|s| s.parse().ok())
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()
}
fn upgrade(dir: &Path, path: &Path, base: &Path, image: PathBuf) -> Result<()> {
    let file = record(dir);
    let before = bytes(&file)?;
    let old: Registration = serde_json::from_slice(&before).map_err(|_| "hooks")?;
    if old.image == image {
        return Ok(());
    }
    if version(base, &old.image).ok_or("changed")? >= version(base, &image).ok_or("changed")?
        || uuid::Uuid::parse_str(&old.pipe).is_err()
        || image
            .to_str()
            .is_none_or(|s| s.contains(['%', '"', '\r', '\n']))
    {
        return Err("changed");
    }
    let new = Registration {
        pipe: old.pipe.clone(),
        image,
    };
    let raw = bytes(path)?;
    let mut doc = document(&raw)?;
    let rules = doc
        .pointer_mut("/hooks/UserPromptSubmit")
        .and_then(Value::as_array_mut)
        .ok_or("changed")?;
    let old_rule = old.rule();
    let new_rule = new.rule();
    let mut matches = rules
        .iter_mut()
        .filter(|v| **v == old_rule || **v == new_rule);
    let rule = matches.next().ok_or("changed")?;
    if matches.next().is_some() {
        return Err("changed");
    }
    if *rule == old_rule {
        *rule = new_rule;
        save(path, &raw, &doc)?;
    }
    // A restart between the two writes only needs to finish the record.
    save(&file, &before, &new)
}
pub fn resume(dir: &Path) -> Option<Registration> {
    if !record(dir).is_file() {
        return None;
    }
    let image = waza_catalog::hook_image().ok()?;
    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
        let _ = upgrade(
            dir,
            &hooks().ok()?,
            &PathBuf::from(base).join("Programs"),
            image.clone(),
        );
    }
    active(dir).filter(|r| r.image == image)
}
pub fn active(dir: &Path) -> Option<Registration> {
    let reg: Registration = serde_json::from_slice(&fs::read(record(dir)).ok()?).ok()?;
    let doc = document(&bytes(&hooks().ok()?).ok()?).ok()?;
    doc.pointer("/hooks/UserPromptSubmit")?
        .as_array()?
        .contains(&reg.rule())
        .then_some(reg)
}
pub fn enable(dir: &Path) -> Result<()> {
    let image = waza_catalog::hook_image()?;
    if image
        .to_str()
        .is_none_or(|s| s.contains(['%', '"', '\r', '\n']))
    {
        return Err("client");
    }
    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
        let _ = upgrade(
            dir,
            &hooks()?,
            &PathBuf::from(base).join("Programs"),
            image.clone(),
        );
    }
    let old = bytes(&record(dir))?;
    let reg = if old.is_empty() {
        let reg = Registration {
            pipe: uuid::Uuid::new_v4().to_string(),
            image,
        };
        save(&record(dir), &old, &reg)?;
        reg
    } else {
        let reg: Registration = serde_json::from_slice(&old).map_err(|_| "hooks")?;
        if reg.image != image || uuid::Uuid::parse_str(&reg.pipe).is_err() {
            return Err("changed");
        }
        reg
    };
    edit(&hooks()?, &reg, true)
}
pub fn disable(dir: &Path) -> Result<()> {
    if let Some(reg) = active(dir) {
        edit(&hooks()?, &reg, false)?;
    }
    match fs::remove_file(record(dir)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err("hooks"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moves_only_exact_opt_in_and_finishes_interrupted_upgrade() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path();
        let path = base.join("hooks.json");
        let reg = Registration {
            pipe: uuid::Uuid::new_v4().to_string(),
            image: base.join("WuMode 0.1.9/cli/wumode.exe"),
        };
        let image = base.join("WuMode 0.1.10/cli/wumode.exe");
        let migrate = || upgrade(base, &path, base, image.clone());
        let custom = json!({"hooks":{"UserPromptSubmit":[{"hooks":[{"command":"custom"}]}]}});
        fs::write(&path, custom.to_string()).unwrap();
        let reset = || fs::write(record(base), serde_json::to_vec(&reg).unwrap()).unwrap();
        reset();
        assert!(migrate().is_err());
        edit(&path, &reg, true).unwrap();
        assert!(
            upgrade(
                base,
                &path,
                base,
                base.join("other/WuMode 0.1.10/cli/wumode.exe")
            )
            .is_err()
        );
        migrate().unwrap();
        reset();
        migrate().unwrap();
        let next: Registration = serde_json::from_slice(&bytes(&record(base)).unwrap()).unwrap();
        assert_eq!(next.pipe, reg.pipe);
        assert_eq!(next.image, image);
        edit(&path, &next, false).unwrap();
        assert_eq!(document(&bytes(&path).unwrap()).unwrap(), custom);
        reset();
        let mut modified = reg.rule();
        modified["hooks"][0]["timeout"] = json!(9);
        let doc = json!({"hooks":{"UserPromptSubmit":[modified]}});
        fs::write(&path, doc.to_string()).unwrap();
        assert!(migrate().is_err());
        assert_eq!(document(&bytes(&path).unwrap()).unwrap(), doc);
    }
    #[test]
    fn waza_hook_idempotent_and_reversible() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("hooks.json");
        let custom = json!({"hooks":{"UserPromptSubmit":[{"hooks":[{"command":"user"}]}],"Stop":[]},"custom":true});
        fs::write(&p, custom.to_string()).unwrap();
        let reg = Registration {
            pipe: uuid::Uuid::new_v4().to_string(),
            image: "C:/test only/cli.exe".into(),
        };
        edit(&p, &reg, true).unwrap();
        edit(&p, &reg, true).unwrap();
        assert_eq!(
            document(&bytes(&p).unwrap()).unwrap()["hooks"]["UserPromptSubmit"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        edit(&p, &reg, false).unwrap();
        assert_eq!(document(&bytes(&p).unwrap()).unwrap(), custom);
        fs::write(&p, "not json").unwrap();
        assert!(edit(&p, &reg, true).is_err());
        assert_eq!(bytes(&p).unwrap(), b"not json");
    }
}
