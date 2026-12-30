use crate::{
    Desktop, quick, waza,
    waza_session::{self as session},
};
use serde_json::{Value, json};
use std::{path::Path, sync::Arc};
use tauri::{AppHandle, Manager, WebviewWindow};
use wumode_core::tools::onboarding::{Result, waza_catalog};

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Prefs {
    pub enabled: bool,
    pub muted: bool,
    pub volume: u8,
    pub scale: u8,
    pub position: i8,
    pub reduced: bool,
    pub edits: bool,
    pub codex: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            enabled: true,
            muted: true,
            volume: 30,
            scale: 100,
            position: 0,
            reduced: false,
            edits: true,
            codex: true,
        }
    }
}
impl Prefs {
    fn valid(self) -> bool {
        self.volume <= 100 && (50..=125).contains(&self.scale) && (-1..=1).contains(&self.position)
    }
}
pub fn read(dir: &Path) -> Prefs {
    let path = dir.join("waza-local.json");
    std::fs::read(path)
        .ok()
        .filter(|v| v.len() <= 1024)
        .and_then(|b| serde_json::from_slice::<Prefs>(&b).ok())
        .filter(|p| p.valid())
        .unwrap_or_default()
}
pub fn write(dir: &Path, p: Prefs) -> Result<()> {
    use std::io::Write;
    if !p.valid() {
        return Err("invalid_request");
    }
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| "unavailable")?;
    tmp.write_all(&serde_json::to_vec(&p).map_err(|_| "invalid_request")?)
        .map_err(|_| "unavailable")?;
    tmp.persist(dir.join("waza-local.json"))
        .map_err(|_| "unavailable")?;
    Ok(())
}
pub fn prefs(app: &AppHandle) -> Prefs {
    #[cfg(feature = "smoke")]
    if std::env::args_os().skip(1).eq(["--waza-session-test"]) {
        return Prefs {
            muted: false,
            ..Default::default()
        };
    }
    app.try_state::<Arc<Desktop>>()
        .map(|d| read(&d.dir))
        .unwrap_or_default()
}

fn allow(w: &WebviewWindow) -> Result<()> {
    (crate::product_enabled() && w.label() == "main" && w.is_visible().unwrap_or(false))
        .then_some(())
        .ok_or("restricted")
}
#[tauri::command]
pub fn waza_preferences(window: WebviewWindow, changes: Option<Prefs>) -> Result<Prefs> {
    allow(&window)?;
    let a = window.app_handle();
    if let Some(p) = changes {
        write(&a.state::<Arc<Desktop>>().dir, p)?;
        session::playback(a, None, Some(p.muted));
        if !p.enabled || !p.codex {
            waza::stop(a);
            session::shutdown(a)
        }
    }
    Ok(prefs(a))
}

#[tauri::command]
pub async fn waza_list(window: WebviewWindow, query: String, refresh: bool) -> Result<Value> {
    allow(&window)?;
    if query.len() > 4096 {
        return Err("invalid");
    }
    let a = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move||{
        if refresh{quick::sync(&a,None)?;}
        quick::catalog(&a,|c|{
            let (cached,size)=session::inventory(&a);
            Ok(json!({"space":c.snapshot.workspace(),"rows":c.snapshot.search(&query),"cached":cached,"bytes":size}))
        })
    }).await.map_err(|_|"unavailable")?
}
#[tauri::command]
pub fn waza_copy(window: WebviewWindow, space: String, id: String, version: u64) -> Result<()> {
    allow(&window)?;
    quick::main_copy(&window, &space, &id, version)
}
#[tauri::command]
pub fn waza_hub(window: WebviewWindow) -> Result<()> {
    allow(&window)?;
    let origin = quick::catalog(window.app_handle(), |c| {
        c.snapshot.origin().map(str::to_owned).ok_or("changed")
    })?;
    crate::overview::open_verified(&format!("{origin}/app/#waza")).map_err(|_| "unavailable")
}
#[tauri::command]
pub fn waza_clear(window: WebviewWindow) -> Result<()> {
    allow(&window)?;
    session::evict(window.app_handle());
    waza::stop(window.app_handle());
    Ok(())
}
#[tauri::command]
pub async fn waza_media(
    window: WebviewWindow,
    id: String,
    space: String,
    download: bool,
) -> Result<tauri::ipc::Response> {
    allow(&window)?;
    let a = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let snap = quick::catalog(&a, |c| {
            if c.snapshot.workspace() != space {
                return Err("changed");
            }
            Ok(c.snapshot.clone())
        })?;
        let effect = snap.effect(&id).ok_or("missing")?.clone();
        let data = if download {
            let d = a.state::<Arc<Desktop>>();
            let bytes = snap.download(&d.dir, &id)?;
            quick::sync(&a, None)?;
            bytes
        } else {
            session::bytes(&a, &id, &effect).ok_or("missing")?
        };
        quick::catalog(&a, |c| {
            if c.snapshot.workspace() != space || c.snapshot.effect(&id) != Some(&effect) {
                return Err("changed");
            }
            Ok(tauri::ipc::Response::new(data))
        })
    })
    .await
    .map_err(|_| "unavailable")?
}
#[tauri::command]
pub async fn waza_adapter(window: WebviewWindow) -> Result<String> {
    if runtime().is_none() {
        return Err("runtime");
    }
    allow(&window)?;
    tauri::async_runtime::spawn_blocking(|| {
        waza_catalog::hook_image()?
            .into_os_string()
            .into_string()
            .map_err(|_| "client")
    })
    .await
    .map_err(|_| "unavailable")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runtime_if_installed() {
        if let Some(image) = runtime() {
            assert!(image.ends_with(r"app\resources\codex.exe"));
        }
    }
    #[test]
    fn local_only_settings() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        assert!(read(p).muted);
        let mut v = Prefs {
            edits: false,
            scale: 85,
            ..Default::default()
        };
        write(p, v).unwrap();
        assert_eq!(read(p), v);
        v.volume = 101;
        assert!(write(p, v).is_err());
        assert_eq!(read(p).volume, 30);
        assert!(serde_json::from_str::<Prefs>(r#"{"path":"file"}"#).is_err());
    }
}

// Resolve only the installed MSIX for this user. Never execute a path
// sent by the WebView, discovered on PATH or supplied by the workspace.
pub(super) fn runtime() -> Option<std::path::PathBuf> {
    use windows_sys::Win32::Storage::Packaging::Appx::{
        GetPackagePathByFullName, GetPackagesByPackageFamily,
    };
    let mut name = std::ptr::null_mut();
    let mut count = 1;
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let mut path = [0u16; 1024];
    let mut n = path.len() as u32;
    // The returned name points into buf for the duration of this call.
    unsafe {
        if GetPackagesByPackageFamily(
            windows_sys::w!("OpenAI.Codex_2p2nqsd0c76g0"),
            &mut count,
            &mut name,
            &mut len,
            buf.as_mut_ptr(),
        ) != 0
            || count != 1
            || name.is_null()
            || GetPackagePathByFullName(name, &mut n, path.as_mut_ptr()) != 0
        {
            return None;
        }
    }
    let base = String::from_utf16(&path[..path.iter().position(|v| *v == 0)?]).ok()?;
    let image = std::path::Path::new(&base).join(r"app\resources\codex.exe");
    image.is_file().then_some(image)
}
