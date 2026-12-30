use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
use wumode_core::processes::{Outcome, Selection, Snapshot, scoped_snapshot};

/// Focus only an existing standalone window. No URLs, launches or input.
#[tauri::command]
pub fn focus_drawing_window(window:tauri::WebviewWindow)->bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW,IsWindowVisible,SetForegroundWindow};
    if !product_enabled() || window.label()!="main" || !window.is_visible().unwrap_or(false) {
        return false;
    }
    let title:Vec<u16>="ComfyUI".encode_utf16().chain([0]).collect();
    unsafe {
        let handle=FindWindowW(std::ptr::null(),title.as_ptr());
        !handle.is_null() && IsWindowVisible(handle)!=0 && SetForegroundWindow(handle)!=0
    }
}

#[derive(Default)]
pub(super) struct Session {
    generation: AtomicU64,
    current: Mutex<Option<Arc<Snapshot>>>,
    page: Mutex<Option<(u64,bool,bool)>>,
    operation: Mutex<()>,
}
impl Session {
    pub(super) fn clear(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut page) = self.page.lock() {
            *page = None;
        }
        if let Ok(mut current) = self.current.lock() {
            *current = None
        }
    }
}
#[derive(Serialize)]
pub struct View {
    generation: u64,
    report: Arc<Snapshot>,
}
fn live(d: &Desktop, w: &tauri::WebviewWindow, generation: u64) -> bool {
    d.processes.generation.load(Ordering::Acquire) == generation
        && w.label() == "main"
        && w.is_visible().unwrap_or(false)
        && d.job.lock().is_ok_and(|j| !j.paused && !j.quitting)
}

#[tauri::command]
pub fn close_processes(state: State<'_, Arc<Desktop>>, window: tauri::WebviewWindow) {
    if window.label() == "main" {
        state.processes.clear()
    }
}
#[tauri::command]
pub async fn read_processes(
    ports: Option<bool>,
    chain: Option<bool>,
    continuous: Option<bool>,
    resume: Option<bool>,
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
) -> Result<Option<View>, ()> {
    if window.label() != "main" {
        return Err(());
    }
    let d = state.inner().clone();
    let generation = d.processes.generation.load(Ordering::Acquire);
    tauri::async_runtime::spawn_blocking(move || read(&d, &window, generation,
        ports.unwrap_or(false), chain.unwrap_or(false), continuous.unwrap_or(false), resume.unwrap_or(false)))
        .await
        .map_err(|_| ())?
}
fn read(d: &Desktop, w: &tauri::WebviewWindow, generation: u64, ports:bool, chain:bool, continuous:bool, resume:bool) -> Result<Option<View>, ()> {
    let _guard = d.processes.operation.try_lock().map_err(|_| ())?;
    let active = || live(d, w, generation);
    let active = || active() && (!continuous || w.is_focused().unwrap_or(false));
    if !active() { return Ok(None); }
    let allowed = *d.processes.page.lock().map_err(|_| ())? == Some((generation, ports, chain));
    if resume && !(continuous && allowed) { return Ok(None); }
    if !continuous || !allowed {
        let prompt = format!("{}读取本机进程名称、进程号、启动身份和 CPU、内存、GPU、显存占用{}{}？路径只用于本机核对，不读命令行或会话，不停止程序。",
            if continuous { "本页在前台时每 10 秒" } else { "仅本次" },
            if ports { "、TCP 监听端口" } else { "" },
            if chain { "、父进程、图标、任务和最近 50 条停止记录" } else { "" });
        if !cleanup::confirm_action(w, &prompt, "读取本机进程") || !active() { return Ok(None); }
    }
    let report = Arc::new(scoped_snapshot(&d.dir, ports, chain, active).map_err(|_| ())?);
    if !active() {
        return Err(());
    }
    let mut slot = d.processes.current.lock().map_err(|_| ())?;
    if d.processes.generation.load(Ordering::Acquire) != generation {
        return Err(());
    }
    let generation = d
        .processes
        .generation
        .compare_exchange(
            generation,
            generation + 1,
            Ordering::AcqRel,
            Ordering::Acquire,
        )
        .map_err(|_| ())?
        + 1;
    *slot = Some(report.clone());
    *d.processes.page.lock().map_err(|_| ())? = continuous.then_some((generation, ports, chain));
    Ok(Some(View { generation, report }))
}
#[derive(serde::Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Action {
    Known { target: Selection, value: bool },
    Stop { targets: Vec<Selection> },
}
#[derive(Serialize)]
pub struct Response {
    changed: bool,
    affected: Vec<u32>,
    results: Vec<Outcome>,
}
#[tauri::command]
pub async fn process_action(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    generation: u64,
    action: Action,
) -> Result<Response, ()> {
    let d = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || act(&d, &window, generation, action))
        .await
        .map_err(|_| ())?
}
fn act(
    d: &Desktop,
    w: &tauri::WebviewWindow,
    generation: u64,
    action: Action,
) -> Result<Response, ()> {
    let _guard = d.processes.operation.try_lock().map_err(|_| ())?;
    let active = || live(d, w, generation);
    if !active() {
        return Err(());
    }
    let report = d
        .processes
        .current
        .lock()
        .map_err(|_| ())?
        .clone()
        .ok_or(())?;
    let answer = match action {
        Action::Known { target, value } => {
            let label = if value {
                "记为已知"
            } else {
                "移出已知分组"
            };
            let changed=report.known(&d.dir,&target,value,|path|{
                active()&&cleanup::confirm_action(w,&format!("将以下程序位置{label}？仅保存位置指纹用于分组，不授予停止权限。\n{path}"),"本机分组")&&active()
            }).map_err(|_|())?;
            Response {
                changed,
                affected: report.same_image(&target).map_err(|_| ())?,
                results: Vec::new(),
            }
        }
        Action::Stop { targets } => {
            let allowed = || {
                active()
                    && d.job
                        .lock()
                        .is_ok_and(|j| !j.delegated() && j.grant.is_none())
            };
            let results=report.stop(&d.dir,&targets,allowed,|names|{
                allowed()&&cleanup::confirm_action(w,&format!("强制结束以下选中进程？可能丢失未保存的数据。不会递归结束子进程。\n{names}"),"确认停止选中进程")&&allowed()
            }).map_err(|_|())?;
            Response {
                affected: Vec::new(),
                changed: !results.is_empty(),
                results,
            }
        }
    };
    Ok(answer)
}

#[tauri::command]
pub async fn explain_process(
    state: State<'_, Arc<Desktop>>,
    window: tauri::WebviewWindow,
    generation: u64,
    target: Selection,
    choice: String,
    online: bool,
) -> Result<serde_json::Value, &'static str> {
    let d = state.inner().clone();
    if !live(&d, &window, generation) {
        return Err("changed");
    }
    let request = d.explain.rotate();
    tauri::async_runtime::spawn_blocking(move || {
        let _one = d.model_query.try_lock().map_err(|_| "busy")?;
        let active = || live(&d,&window,generation) && d.explain.valid(&d,&window,request);
        let report = d.processes.current.lock().map_err(|_|"changed")?.clone().ok_or("changed")?;
        let (name, labels) = report.analysis_info(&target).map_err(|_|"changed")?;
        if !active(){return Err("changed")}
        if online && !cleanup::confirm_action(&window,
            &format!("仅用程序名 {name} 查询 Microsoft Learn，没有匹配时再查询 File.net？不发送路径、命令行或进程列表。发给 AI 前会显示文件版本信息和资料摘要。"),"联网查询进程用途") {
            return Err("denied");
        }
        model_settings::process::analyze(&d.dir,generation,(name, labels),&choice,online,active,|preview|
            active() && rfd::MessageDialog::new().set_parent(&window)
                .set_title(crate::language::text("这是什么？ · 确认发送给所选 AI"))
                .set_description(preview)
                .set_buttons(rfd::MessageButtons::OkCancel)
                .show() == rfd::MessageDialogResult::Ok && active())
    }).await.map_err(|_|"provider")?
}
