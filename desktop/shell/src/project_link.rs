//! Optional Deck entry point for the CLI's manual project link flow.
use super::*;
use tauri::Emitter;
use wumode_core::tools::bridge::workspace::{Report, Target};
use wumode_core::{skill_roots, tools::onboarding};

fn available(window: &tauri::WebviewWindow) -> bool {
    require_main(window).is_ok() && product_enabled()
}

// Read only the local Deck registration. A project count of zero can also
// mean offline or no receiving grant. Never probe the network from the rail.
#[tauri::command]
pub async fn deck_pairing(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
) -> Result<bool, ()> {
    if !product_enabled() || !matches!(window.label(), "main" | "worktrees")
        || !window.is_visible().unwrap_or(false)
    {
        return Err(());
    }
    let dir = state.dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        match deck_hub(&dir).map_err(|_| ())? {
            Some(origin) => Ok(!origin.is_empty()),
            None => model_settings::assistant::settings(&dir, None, None)
                .map(|s| !s.is_null())
                .map_err(|_| ()),
        }
    })
    .await
    .map_err(|_| ())?
}

#[tauri::command]
pub async fn workspace_access(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    target: Target,
) -> Result<Report, &'static str> {
    let d = state.inner().clone();
    if deck_hub(&d.dir).map_err(|_| "unavailable")?.as_deref() == Some("") { return Err("unconfigured"); }
    let probe = active_job(&d, &window)?
        .workspace_access
        .begin(target)
        .ok_or("invalid_target")?;
    let result = tauri::async_runtime::spawn_blocking(move || probe.run())
        .await
        .map_err(|_| "unavailable")?;
    active_job(&d, &window)?
        .workspace_access
        .finish(result)
        .ok_or("stale_target")
}

use onboarding::{Binding, Project};
use wumode_core::model_settings::assistant::{deck_hub, set_deck_hub};

#[tauri::command]
pub fn disconnect_deck_hub(state: State<'_, Arc<Desktop>>, window: tauri::WebviewWindow, device: Option<String>) -> onboarding::Result<()> {
    if !available(&window) { return Err("unavailable"); }
    let mut job = state.job.lock().map_err(|_| "unavailable")?;
    if PAIRING.load(Ordering::SeqCst) != 0 { return Err("busy"); }
    onboarding::cancel_pair(&state.dir)?;
    set_deck_hub(&state.dir, "", device.as_deref()).map_err(|_| "changed")?;
    crate::quick::invalidate(&window);
    job.project_catalog = Catalog { revision: job.project_catalog.revision + 1, ..Default::default() };
    job.workspace_access.invalidate();
    drop(job);
    state.monitor.lock().map_err(|_| "unavailable")?.sync_host(None);
    Ok(())
}
use std::sync::atomic::{AtomicU8, Ordering};

// One active pairing per application. Cancellation stops future polls.
static PAIRING: AtomicU8 = AtomicU8::new(0);
#[tauri::command]
pub fn cancel_pairing(state: State<'_, Arc<Desktop>>, window: tauri::WebviewWindow, discard: bool) -> onboarding::Result<()> {
    if window.label() != "main" {return Err("unavailable")}
    let next=if discard {2} else {3};
    if PAIRING.compare_exchange(1,next,Ordering::SeqCst,Ordering::SeqCst).is_err() && discard {
        onboarding::cancel_pair(&state.dir)?;
    }
    Ok(())
}

pub fn supervise_pairing(app:&AppHandle){
    let handle=app.clone();
    let weak=Arc::downgrade(app.state::<Arc<Desktop>>().inner());
    std::thread::spawn(move||{
        while let Some(d)=weak.upgrade(){
            let Ok(job)=d.job.lock() else{break};
            if job.quitting{break}
            let ready=!job.paused && !job.pending_work();
            drop(job);
            if ready && onboarding::has_pair(&d.dir)
                && PAIRING.compare_exchange(0,1,Ordering::SeqCst,Ordering::SeqCst).is_ok(){
                let result=onboarding::resume_pair(&d.dir,||{
                    PAIRING.load(Ordering::SeqCst)==1 && d.job.lock().is_ok_and(|j|!j.paused && !j.quitting)
                });
                if PAIRING.load(Ordering::SeqCst)==2 {let _=onboarding::cancel_pair(&d.dir);}
                if result.is_ok(){
                    if let Ok(mut j)=d.job.lock(){
                        j.workspace_access.invalidate();
                        j.project_catalog=Catalog{revision:j.project_catalog.revision+1,..Default::default()};
                    }
                    if let Some(window)=handle.get_webview_window("main"){crate::quick::invalidate(&window);}
                    let _=handle.emit("hub-connection-restored",());
                }
                PAIRING.store(0,Ordering::SeqCst);
            }
            std::thread::sleep(std::time::Duration::from_secs(8));
        }
    });
}

#[tauri::command]
pub async fn pair_hub(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    origin: String,
    progress: tauri::ipc::Channel<String>,
) -> onboarding::Result<String> {
    let d = state.inner().clone();
    ready(&d, &window)?;
    tauri::async_runtime::spawn_blocking(move || {
        PAIRING
            .compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| "busy")?;
        if d.candidates.try_lock().is_err() {
            PAIRING.store(0, Ordering::SeqCst);
            return Err("busy");
        }
        let result = onboarding::pair(
            &d.dir,
            &origin,
            |challenge| {
                ready(&d, &window)?;
                progress
                    .send(challenge[..12].to_string())
                    .map_err(|_| "cancelled")?;
                overview::open_verified(&format!("{origin}/owner/#connect={challenge}"))
                    .map_err(|_| "browser")
            },
            || {
                PAIRING.load(Ordering::SeqCst) == 1
                    && d.job.lock().is_ok_and(|j| !j.quitting && !j.paused)
            },
        );
        let result=if PAIRING.load(Ordering::SeqCst)==2 && result.is_err(){
            onboarding::cancel_pair(&d.dir).and(Err("cancelled"))
        }else{result};
        if result.is_ok(){crate::quick::invalidate(&window);}
        PAIRING.store(0, Ordering::SeqCst);
        result
    })
    .await
    .map_err(|_| "unavailable")?
}

#[derive(Default)]
pub(super) struct Catalog {
    revision: u64,
    projects: Vec<Project>,
    selected: Option<Project>,
    folder: Option<Folder>,
}

#[derive(Clone, Serialize)]
pub struct Folder {
    #[serde(skip)]
    scope: Vec<u8>,
    path: String,
    binding: Option<Binding>,
}

#[derive(Serialize)]
pub struct View {
    revision: u64,
    projects: Vec<Project>,
    selected: Option<Project>,
    folder: Option<Folder>,
    access: Option<Report>,
}

// Local display only. Do not query the Hub, refresh a credential or infer an
// identity from the first catalogue item when the user has not selected one.
#[derive(Serialize)]
pub struct DisplayRoute {
    workspace: String,
    device: String,
    agent: &'static str,
    pending: bool,
    workspace_access: bool,
}

impl Catalog {
    fn display_route(&self, origin: &str) -> Option<DisplayRoute> {
        let selected = self.selected.as_ref()?;
        let current = self.projects.iter().find(|row| row.same(selected))?;
        if origin.is_empty() || current.origin != origin || current.name.is_none() {
            return None;
        }
        let target = Target::from(current);
        if !target.valid() {
            return None;
        }
        Some(DisplayRoute {
            workspace: current.workspace_id.clone(),
            device: current.device_id.clone(),
            agent: "codex", // The same fixed agent as Target::from.
            pending: current.access_pending,
            workspace_access: current.business_access,
        })
    }
}

#[tauri::command]
pub async fn deck_device_summary(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
) -> onboarding::Result<Option<DisplayRoute>> {
    let d = state.inner().clone();
    ready(&d, &window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(origin) = deck_hub(&d.dir).map_err(|_| "unavailable")? else {
            return Ok(None);
        };
        let job = active_job(&d, &window)?;
        Ok(job.project_catalog.display_route(&origin))
    })
    .await
    .map_err(|_| "unavailable")?
}

impl Catalog {
    pub(super) fn known_hub(&self, origin: &str) -> bool {
        self.projects.iter().any(|r| r.origin == origin)
            || self.selected.as_ref().is_some_and(|r| r.origin == origin)
    }
    fn get(&self, revision: u64, index: usize) -> onboarding::Result<Project> {
        if self.revision != revision {
            return Err("changed");
        }
        self.projects.get(index).cloned().ok_or("changed")
    }
    fn publish(&mut self, access: Option<Report>) -> View {
        self.revision += 1;
        View {
            revision: self.revision,
            projects: self.projects.clone(),
            selected: self.selected.clone(),
            folder: self.folder.clone(),
            access,
        }
    }
}
#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    List,
    Select {
        revision: u64,
        index: usize,
    },
    Sync {
        revision: u64,
        index: usize,
        #[serde(default)]
        select: bool,
    },
    Folder,
    Bind {
        revision: u64,
        index: usize,
        unlink: bool,
    },
}

fn ready(d: &Desktop, w: &tauri::WebviewWindow) -> onboarding::Result<()> {
    active_job(d, w).map(drop)
}

fn active_job<'a>(
    d: &'a Desktop,
    w: &tauri::WebviewWindow,
) -> onboarding::Result<std::sync::MutexGuard<'a, Job>> {
    if !available(w) {
        return Err("unavailable");
    }
    let j = d.job.lock().map_err(|_| "unavailable")?;
    if j.paused || j.quitting {
        Err("unavailable")
    } else {
        Ok(j)
    }
}

// The browser can read a listed project without changing the saved working target.
// Only an index into the current native catalog is accepted, never a supplied route.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BriefChoice {
    revision: u64,
    index: usize,
}

impl Catalog {
    fn brief_row(
        &self, origin: &str, project: &str, ticket: Option<&str>, browse: Option<&BriefChoice>,
    ) -> onboarding::Result<Project> {
        let row = if let Some(choice) = browse {
            if ticket.is_some() {
                return Err("restricted");
            }
            let p = self.get(choice.revision, choice.index)?;
            if !p.business_access {
                return Err("restricted");
            }
            p
        } else {
            let selected = self.selected.as_ref().ok_or("changed")?;
            self.projects.iter().find(|p| p.same(selected)).cloned().ok_or("changed")?
        };
        if row.project_id != project || row.access_pending || row.name.is_none() || row.origin != origin {
            return Err("changed");
        }
        Ok(row)
    }
}

#[tauri::command]
pub async fn deck_project_brief(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    project: String,
    ticket: Option<String>,
    browse: Option<BriefChoice>,
) -> onboarding::Result<serde_json::Value> {
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let route = || -> onboarding::Result<(u64, Project)> {
            let origin = deck_hub(&d.dir).map_err(|_| "unavailable")?;
            let j = active_job(&d, &window)?;
            let c = &j.project_catalog;
            let row = c.brief_row(
                origin.as_deref().ok_or("changed")?, &project, ticket.as_deref(), browse.as_ref(),
            )?;
            Ok((c.revision, row))
        };
        let (version, row) = route()?;
        let result = row.project_brief(ticket.as_deref())?;
        let (fresh, current) = route()?;
        if fresh != version || !current.same(&row) {
            return Err("changed");
        }
        Ok(result)
    }).await.map_err(|_| "unavailable")?
}

#[tauri::command]
pub async fn hub_projects(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    request: Request,
) -> onboarding::Result<View> {
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || execute(d, window, request))
        .await
        .map_err(|_| "unavailable")?
}

fn execute(
    d: Arc<Desktop>,
    window: tauri::WebviewWindow,
    request: Request,
) -> onboarding::Result<View> {
    let _lock = d.candidates.try_lock().map_err(|_| "busy")?;
    ready(&d, &window)?;
    let thread = onboarding::thread()?;
    let scope = deck_hub(&d.dir).map_err(|_| "unavailable")?;
    if scope.as_deref() == Some("") { return Err("unconfigured"); }
    let get = |revision, index| {
        d.job
            .lock()
            .map_err(|_| "unavailable")?
            .project_catalog
            .get(revision, index)
    };
    let verify = |row: &mut Project| -> onboarding::Result<Report> {
        let probe = active_job(&d, &window)?
            .workspace_access
            .begin(Target::from(&*row))
            .ok_or("changed")?;
        probe.select(row)
    };
    let remember = |view: View, explicit: bool| {
        if let (Some(p), Some(access)) = (&view.selected, &view.access) {
            let chosen = explicit && access.ready_workspace();
            let _ = onboarding::relocation::observed(&d.dir, p, chosen);
        }
        Ok(view)
    };
    match request {
        Request::List | Request::Sync { .. } => {
            let (previous, cached, folder) = {
                let j = d.job.lock().map_err(|_| "unavailable")?;
                (
                    j.project_catalog.selected.clone(),
                    j.project_catalog.projects.clone(),
                    j.project_catalog.folder.clone(),
                )
            };
            let syncing = if let Request::Sync {
                revision,
                index,
                select,
            } = request
            {
                let source = get(revision, index)?;
                if !source.access_pending
                    || !source.business_access
                    || (!select && !previous.as_ref().is_some_and(|p| source.same(p)))
                {
                    return Err("changed");
                }
                source.verify(&thread, true)?;
                Some(source)
            } else {
                None
            };
            let mut projects = match wumode_core::model_settings::assistant::projects::workspace_catalog(&d.dir, &thread) {
                Ok(rows) => rows,
                Err("unconfigured") => {
                    // A missing Client profile is not proof of an empty Hub.
                    let linked = wumode_core::model_settings::assistant::projects::read(
                        &d.dir,
                        Default::default(),
                        None,
                        None,
                    )
                    .map_err(|_| "unconfigured")?;
                    if linked["state"] == "listed"
                        && linked["projects"].as_array().is_some_and(Vec::is_empty)
                    {
                        return Err("empty");
                    }
                    return Err("unconfigured");
                }
                Err(e) => return Err(e),
            };
            if let Some(hub) = &deck_hub(&d.dir).map_err(|_| "unavailable")? {
                projects.retain(|p| p.origin == *hub);
                if projects.is_empty() { return Err("empty"); }
            }
            let previous = previous.filter(|old| projects.iter().any(|row| row.same(old)));
            let resume = syncing.is_none() && previous.is_none() && projects.len() > 1;
            let mut selected = match syncing.as_ref().or(previous.as_ref()) {
                Some(old) => projects.iter().position(|p| old.same(p)),
                None if resume => onboarding::relocation::preferred(&d.dir, &projects),
                None => (projects.len() == 1).then_some(0),
            };
            if syncing.is_some() {
                let p = &projects[selected.ok_or("changed")?];
                if p.access_pending || !p.business_access {
                    return Err("pending");
                }
            }
            // Look up optional labels first. The selected route gets its own
            // fresh overview and access check immediately before publication.
            let mut missing = Vec::new();
            for (index, p) in projects.iter_mut().enumerate() {
                if Some(index) == selected {
                    continue;
                }
                p.name = cached
                    .iter()
                    .find(|old| !p.business_access && old.same(p))
                    .and_then(|old| old.name.clone());
                if p.name.is_none() {
                    missing.push(p);
                }
            }
            for chunk in missing.chunks_mut(4) {
                ready(&d, &window)?;
                std::thread::scope(|scope| {
                    for p in chunk {
                        scope.spawn(|| {
                            p.name = p.label(&thread).ok();
                        });
                    }
                });
            }
            // A stale local binding must not come back after a failed write or a replaced directory.
            let folder = folder.and_then(|mut folder| {
                let path = std::path::Path::new(&folder.path);
                let grant = skill_roots::grant(&d.dir, path, false).ok()?;
                if grant.scope().ok()? != folder.scope {
                    return None;
                }
                folder.binding = onboarding::binding(&thread, path).ok()?;
                Some(folder)
            });
            let report = match selected.map(|i| verify(&mut projects[i])).transpose() {
                Ok(Some(r)) if r.ready_workspace() => Some(r),
                _ if resume => {
                    // A stale preference must not block choosing a different project.
                    selected = None;
                    None
                }
                Ok(_) if syncing.is_some() => return Err("changed"),
                other => other?,
            };
            let mut j = active_job(&d, &window)?;
            if deck_hub(&d.dir).map_err(|_| "unavailable")? != scope { return Err("changed"); }
            let access = report
                .map(|r| j.workspace_access.finish(r).ok_or("changed"))
                .transpose()?;
            j.project_catalog.folder = folder;
            j.project_catalog.selected = selected.map(|i| projects[i].clone()).or(previous);
            j.project_catalog.projects = projects;
            let view = j.project_catalog.publish(access);
            drop(j);
            remember(view, syncing.is_some())
        }
        Request::Select { revision, index } => {
            let mut p = get(revision, index)?;
            let report = verify(&mut p)?;
            let mut j = active_job(&d, &window)?;
            j.project_catalog.get(revision, index)?;
            let access = j.workspace_access.finish(report).ok_or("changed")?;
            j.project_catalog.projects[index] = p.clone();
            j.project_catalog.selected = Some(p);
            let view = j.project_catalog.publish(Some(access));
            drop(j);
            remember(view, true)
        }
        Request::Folder => {
            let path = rfd::FileDialog::new()
                .set_parent(&window)
                .set_title(crate::language::text("选择要管理绑定的本机目录"))
                .pick_folder()
                .ok_or("cancelled")?;
            ready(&d, &window)?;
            let grant = skill_roots::grant(&d.dir, &path, false).map_err(|_| "directory")?;
            let scope = grant.scope().map_err(|_| "directory")?;
            let label = path
                .to_str()
                .filter(|s| {
                    !s.chars().any(|c| {
                        c.is_control()
                            || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                    })
                })
                .ok_or("directory")?;
            let binding = onboarding::binding(&thread, &path)?;
            let mut j = active_job(&d, &window)?;
            j.project_catalog.folder = Some(Folder {
                scope,
                path: label.to_owned(),
                binding,
            });
            Ok(j.project_catalog.publish(None))
        }
        Request::Bind {
            revision,
            index,
            unlink,
        } => {
            let p = get(revision, index)?;
            let folder = d
                .job
                .lock()
                .map_err(|_| "unavailable")?
                .project_catalog
                .folder
                .clone()
                .ok_or("directory")?;
            let name = p.verify(&thread, false)?;
            let path = std::path::Path::new(&folder.path);
            let grant = skill_roots::grant(&d.dir, path, false).map_err(|_| "directory")?;
            if grant.scope().map_err(|_| "directory")? != folder.scope {
                return Err("directory");
            }
            let action = if unlink {
                "解除绑定"
            } else if folder.binding.is_some() {
                "更改绑定"
            } else {
                "绑定目录"
            };
            let old = folder
                .binding
                .as_ref()
                .map(|b| b.project_id.as_str())
                .unwrap_or("未绑定");
            let text = format!(
                "{action}？\n{}\n原绑定　{old}\n项目　{name} · {}\n{}\n只修改本机目录绑定，不改变 Hub 授权或 Git 远程仓库。",
                folder.path, p.project_id, p.origin
            );
            ready(&d, &window)?;
            if !cleanup::confirm_action(&window, &text, "确认项目目录变更") {
                return Err("cancelled");
            }
            ready(&d, &window)?;
            get(revision, index)?;
            let binding = p.apply(&thread, path, folder.binding.as_ref(), unlink)?;
            let mut j = d.job.lock().map_err(|_| "unavailable")?;
            j.workspace_access.invalidate();
            j.project_catalog.folder = Some(Folder { binding, ..folder });
            Ok(j.project_catalog.publish(None))
        }
    }
}

use onboarding::relocation;
use serde_json::{Value, json};

#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MoveRequest {
    Routes,
    Health {
        key: String,
    },
    Run {
        key: String,
        action: relocation::Action,
    },
}

#[tauri::command]
pub async fn hub_relocation(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    request: MoveRequest,
) -> onboarding::Result<Value> {
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        ready(&d, &window)?;
        let (key, action) = match request {
            MoveRequest::Routes => return Ok(json!(relocation::routes(&d.dir)?)),
            MoveRequest::Health { key } => return relocation::health(&d.dir, &key),
            MoveRequest::Run { key, action } => (key, action),
        };
        let _lock = d.candidates.try_lock().map_err(|_| "busy")?;
        let can_change = || {
            PAIRING.load(Ordering::SeqCst) == 0
                && active_job(&d, &window).is_ok_and(|j| !j.pending_work())
        };
        if !can_change() {
            return Err("busy");
        }
        let outcome = relocation::run(&d.dir, &key, action, |prompt| {
            can_change() && cleanup::confirm_action(&window, prompt, "WuMode Hub") && can_change()
        })?;
        if let Some(old) = outcome.moved {
            crate::quick::invalidate(&window);
            let mut j = d.job.lock().map_err(|_| "unavailable")?;
            j.workspace_access.invalidate();
            let c = &mut j.project_catalog;
            c.projects.retain(|p| !(old.same(p) || (old.business_access && p.business_access
                && p.origin == old.origin && p.device_id == old.device_id && p.workspace_id == old.workspace_id)));
            if c.selected.as_ref().is_some_and(|p| old.same(p)) {
                c.selected = outcome.refreshed.clone();
            }
            if let Some(row) = outcome.refreshed {
                c.projects.push(row);
            }
            c.revision += 1;
        }
        Ok(outcome.view)
    })
    .await
    .map_err(|_| "unavailable")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_rejects_stale_choices_and_untrusted_hub() {
        let mut c = Catalog::default();
        c.projects.push(Project {
            project_id: "project".into(),
            workspace_id: "workspace".into(),
            device_id: "device".into(),
            origin: "https://hub.example".into(),
            use_device_flag: true,
            business_access: true,
            access_pending: false,
            name: None,
        });
        let rev = c.publish(None).revision;
        assert!(c.known_hub("https://hub.example"));
        assert!(!c.known_hub("https://other.example"));
        assert!(c.get(rev, 0).is_ok());
        assert_eq!(c.get(rev, 1), Err("changed"));
        c.publish(None);
        assert_eq!(c.get(rev, 0), Err("changed"));
    }
    #[test]
    fn browser_brief_is_scoped_read_only_and_never_resolves_tickets() {
        let mut c = Catalog::default();
        let origin = "https://hub.example";
        c.projects.push(Project {
            project_id: "one".into(), workspace_id: "workspace".into(),
            device_id: "device".into(), origin: origin.into(),
            use_device_flag: true, business_access: true,
            access_pending: false, name: Some("Spring".into()),
        });
        let choice = BriefChoice { revision: c.publish(None).revision, index: 0 };
        let read = |c: &Catalog| c.brief_row(origin, "one", None, Some(&choice));
        assert_eq!(read(&c).unwrap(), c.projects[0]);
        assert!(c.selected.is_none());
        assert!(c.brief_row(origin, "one", None, None).is_err());
        assert!(c.brief_row(origin, "one", Some("ticket"), Some(&choice)).is_err());
        assert!(c.brief_row(origin, "other", None, Some(&choice)).is_err());
        assert!(c.brief_row("https://other.example", "one", None, Some(&choice)).is_err());
        c.projects[0].access_pending = true;
        assert!(read(&c).is_err());
        c.projects[0].access_pending = false;
        c.projects[0].business_access = false;
        assert!(read(&c).is_err());
        c.projects[0].business_access = true;
        c.publish(None);
        assert!(read(&c).is_err());
    }
    #[test]
    fn display_identity_never_guesses_or_follows_stale_selections() {
        let mut c = Catalog::default();
        let origin = "https://hub.example";
        let project = Project {
            project_id: "aa7952c0-2bdc-46c0-a993-6112b18c4ef7".into(),
            workspace_id: "3a80c125-01fe-4544-a830-83a72b52b9da".into(),
            device_id: "2f9f1244-8db7-44b2-8e93-730e4a449367".into(),
            origin: origin.into(),
            use_device_flag: true,
            business_access: true,
            access_pending: false,
            name: Some("example".into()),
        };
        c.projects.push(project.clone());
        assert!(c.display_route(origin).is_none());
        c.selected = Some(project);
        assert!(c.display_route("https://unrelated.example").is_none());
        assert_eq!(c.display_route(origin).unwrap().agent, "codex");
        c.projects[0].access_pending = true;
        assert!(c.display_route(origin).unwrap().pending);
        c.projects[0].device_id.clear();
        assert!(c.display_route(origin).is_none());
    }
    #[test]
    fn webview_cannot_supply_a_path_or_route() {
        for field in ["path", "project_id", "origin", "args"] {
            let mut v = serde_json::json!({"kind":"bind","revision":1,"index":0,"unlink":false});
            assert!(serde_json::from_value::<Request>(v.clone()).is_ok());
            v[field] = "injected".into();
            assert!(serde_json::from_value::<Request>(v).is_err());
        }
    }
}
