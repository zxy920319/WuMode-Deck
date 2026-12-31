//! Only the visible opt-in command may edit the current user's hook list.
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
