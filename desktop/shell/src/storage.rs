//! The discovery drawer submits a native picker receipt, never a renderer path.
use super::*;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use wumode_core::{
    saved,
    worktrees::patrol::review::{
        self,
        workspace::{budget, projects},
    },
};

struct PendingFolder {
    receipt: u64,
    selected: Instant,
    path: PathBuf,
    scope: Vec<u8>,
}
static PENDING: Mutex<Option<PendingFolder>> = Mutex::new(None);
static SERIAL: AtomicU64 = AtomicU64::new(1);

fn visible(w: &tauri::WebviewWindow) -> bool {
    product_enabled() && w.label() == "main" && w.is_visible().unwrap_or(false)
}

#[tauri::command]
pub async fn pick_inventory_folder(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
) -> Result<Option<Value>, String> {
    if !visible(&window) {
        return Err("hidden".into());
    }
    let Some(folder) = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_title(crate::language::text("选择本次允许扫描的本地目录"))
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let grant =
        Grant::inventory(folder.path(), &state.dir, &[], false).map_err(|_| "unavailable")?;
    let receipt = SERIAL.fetch_add(1, Ordering::Relaxed);
    let label = grant.ranges().remove(0);
    if !visible(&window) {
        return Ok(None);
    }
    *PENDING.lock().map_err(|_| "busy")? = Some(PendingFolder {
        receipt,
        selected: Instant::now(),
        path: folder.path().to_owned(),
        scope: grant.scope().map_err(|_| "unavailable")?,
    });
    Ok(Some(json!({"receipt":receipt,"label":label})))
}

#[tauri::command]
pub async fn start_inventory_folder(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    receipt: Option<u64>,
    choice: Option<[u8; 16]>,
    remember: bool,
) -> Result<Option<Value>, String> {
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if !visible(&window) || !distribution_ready() {
            return Err("unavailable".into());
        }
        let image = worker_image().map_err(|_| "worker")?;
        let _gate = d.candidates.try_lock().map_err(|_| "busy")?;
        let idle = || -> Result<(), String> {
            let job = d.job.lock().map_err(|_| "busy")?;
            if job.paused || job.quitting || job.draining() || job.pending_work() {
                return Err("busy".into());
            }
            Ok(())
        };
        idle()?;
        let grant = match (receipt, choice) {
            (Some(id), None) => {
                let pending = PENDING.lock().map_err(|_| "busy")?;
                let picked = pending
                    .as_ref()
                    .filter(|v| v.receipt == id && v.selected.elapsed() < Duration::from_secs(900))
                    .ok_or("expired")?;
                let grant =
                    Grant::inventory(&picked.path, &d.dir, &[], false).map_err(|_| "expired")?;
                if grant.scope().map_err(|_| "expired")? != picked.scope {
                    return Err("expired".into());
                }
                grant
            }
            (None, Some(id)) => {
                saved::authorize(&d.dir, id, false, |_| true).map_err(|_| "expired")?
            }
            _ => return Err("expired".into()),
        };
        let label = grant.ranges().remove(0);
        let save = remember && choice.is_none();
        let confirmed = if save {
            folder_confirm::confirm(
                &window,
                std::slice::from_ref(&label),
                true,
                "保存为常用目录并开始本次只读扫描。不会登记项目。",
            )?
        } else {
            folder_confirm::confirm_once(&window, std::path::Path::new(&label), &[])?
        };
        if !confirmed || !visible(&window) {
            return Ok(None);
        }
        idle()?;
        if let Some(id) = receipt {
            let mut slot = PENDING.lock().map_err(|_| "busy")?;
            if slot.as_ref().map(|v| v.receipt) != Some(id) {
                return Err("expired".into());
            }
            slot.take();
        }
        let choice = if save {
            Some(saved::remember(&d.dir, std::path::Path::new(&label)).map_err(|_| "save")?)
        } else {
            choice
        };
        // Bind the receipt to the worker's actual run even if a different scan
        // is published before the renderer receives the next snapshot.
        let (send, recv) = std::sync::mpsc::sync_channel(1);
        run_selected(
            d.clone(),
            image,
            grant.quick().map_err(|_| "unavailable")?,
            false,
            ScanSelection {
                choice,
                remaining: vec![],
            },
            false,
            move |s| {
                let _ = send.try_send(s.id);
            },
        )?;
        let id = recv.recv().map_err(|_| "unavailable")?;
        Ok(Some(
            json!({"label":label,"id":id,"remembered":choice.is_some()}),
        ))
    })
    .await
    .map_err(|_| "interrupted")?
}

#[tauri::command]
pub async fn inventory_map(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    id: i64,
    filter: String,
    group: Option<String>,
    offset: u64,
) -> Result<Value, &'static str> {
    if !visible(&window) {
        return Err("hidden");
    }
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        wumode_core::discovery::inventory_map(&d.dir, id, &filter, group.as_deref(), offset)
            .map_err(|_| "expired")
    })
    .await
    .map_err(|_| "interrupted")?
}

#[tauri::command]
pub async fn folder_history(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
) -> Result<Vec<wumode_core::reports::folders::FolderTrend>, &'static str> {
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let active = || visible(&window) && d.job.lock().is_ok_and(|j| !j.quitting && !j.paused);
        if !active() { return Err("unavailable"); }
        let rows = wumode_core::reports::folders::folders(&d.dir, active).map_err(|_| "unavailable")?;
        active().then_some(rows).ok_or("unavailable")
    }).await.map_err(|_| "interrupted")?
}

#[tauri::command]
pub async fn deletion_summary(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
) -> Result<Value, &'static str> {
    if !visible(&window) {
        return Err("hidden");
    }
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (cfg, paused, running) = {
            let j = d.job.lock().map_err(|_| "busy")?;
            if j.patrol.restore_unverified {
                return Err("unavailable");
            }
            (j.patrol.config.clone(), j.paused, j.patrol.running)
        };
        // The workspace inspection walks every authorized saved folder. The
        // daily growth report has its own (possibly smaller) root selection.
        let roots = saved::list(&d.dir).ok().and_then(|list| {
            list.into_iter()
                .map(|choice| {
                    let mut path = PathBuf::new();
                    let _pin = saved::authorize(&d.dir, choice.id, false, |p| {
                        path = p.into();
                        true
                    })
                    .ok()?;
                    path.canonicalize().ok()
                })
                .collect::<Option<Vec<_>>>()
        });
        let paths = roots.as_ref().map(|v| {
            v.iter()
                .map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_string())
                .collect::<Vec<_>>()
        });
        let panel = review::panel(&d.dir).ok();
        let (policies, budgets) = match (&panel, &roots) {
            (Some(data), Some(roots)) => (
                projects::policy::review_conditions(&d.dir, data, roots).ok(),
                budget::review_conditions(&d.dir, data, roots).ok(),
            ),
            _ => (None, None),
        };
        if !visible(&window) {
            return Err("hidden");
        }
        let j = d.job.lock().map_err(|_| "busy")?;
        if j.patrol.restore_unverified
            || j.patrol.config != cfg
            || j.paused != paused
            || j.patrol.running != running
            || j.quitting
        {
            return Err("changed");
        }
        Ok(
            json!({"global":cfg.recycle,"scheduled":!cfg.roots.is_empty(),"hour":cfg.hour,
            "alerts":cfg.alerts,"limit":cfg.limit,"paused":paused,"running":running,
            "next":worktree_patrol::NEXT.load(Ordering::Relaxed),
            "roots":paths,"projects":policies,"budgets":budgets}),
        )
    })
    .await
    .map_err(|_| "interrupted")?
}

use wumode_core::worktrees::patrol::review::workspace::batch::Batch;
static BATCH: Mutex<Option<(u64, Batch)>> = Mutex::new(None);
#[tauri::command]
pub async fn batch_inventory(
 state:State<'_,Arc<Desktop>>,window:tauri::WebviewWindow,id:i64,session:Option<u64>,at:usize,offset:usize,toggle:Option<usize>,cancel:bool
)->Result<Value,String>{
 let d=state.inner().clone();
 tauri::async_runtime::spawn_blocking(move||{
 let mut slot=BATCH.lock().map_err(|_|"busy")?;
 if let Some(key)=session {
 if slot.as_ref().map(|x|x.0)!=Some(key){return Err("expired".into())}
 if cancel{slot.take();return Ok(Value::Null)}
 }
 if !visible(&window){return Err("hidden".into())}
 if session.is_none(){
 let batch=Batch::open(&d.dir,id,||d.job.lock().is_ok_and(|j|!j.paused&&!j.quitting)).map_err(|e|e.to_string())?;
 *slot=Some((SERIAL.fetch_add(1,Ordering::Relaxed),batch));
 }
 let (key,batch)=slot.as_mut().ok_or("expired")?;
 let mut page=batch.page(at,offset,toggle).map_err(|e|e.to_string())?;
 page["session"]=json!(key);
 Ok(page)
 }).await.map_err(|_|"interrupted")?
}

#[tauri::command]
pub async fn delete_batch(state:State<'_,Arc<Desktop>>,window:tauri::WebviewWindow,session:u64,progress:tauri::ipc::Channel<(usize,usize)>)->Result<Option<Value>,String>{
 let d=state.inner().clone();
 tauri::async_runtime::spawn_blocking(move||{
 let _gate=d.candidates.try_lock().map_err(|_|"busy")?;
 let live=||d.job.lock().is_ok_and(|j|!j.paused&&!j.quitting&&!j.draining());
 if !visible(&window)||!live()||!distribution_ready(){return Err("unavailable".into())}
 let mut slot=BATCH.lock().map_err(|_|"busy")?;
 let (_,batch)=slot.as_ref().filter(|(k,_)|*k==session).ok_or("expired")?;
 use cleanup::cleanup_space::Space;
 let space=std::cell::RefCell::new(None);
 let mut result=batch.execute(&d.dir,live,|m|cleanup::confirm_action(&window,m,"永久删除所选项目？")&&visible(&window),|done,total,root|{
    // Contents stay on the selected volume. Reparse targets are never followed.
    if done==0{space.replace(Space::start([root]));}
    let _=progress.send((done,total));
 }).map_err(|e|e.to_string())?;
 if let Some(report)=result.as_mut(){
    report["freeDelta"]=json!(space.into_inner().and_then(Space::delta));
    slot.take();
 }
 Ok(result)
 }).await.map_err(|_|"interrupted")?
}
