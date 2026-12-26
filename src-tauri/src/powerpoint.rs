//! PowerPoint's own rendering engine. Rust owns source authorization,
//! the slideshow window, monitor placement and the lifetime of our COM worker.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Mutex};
use tauri::{AppHandle, Manager, WebviewWindow, PhysicalPosition, PhysicalSize};

#[derive(Default)]
pub struct PptStore(Mutex<Store>);
#[derive(Default)]
struct Store {
    files: HashMap<String, PathBuf>,
    #[cfg(windows)] worker: Option<platform::Worker>,
    active: Option<Active>,
}
#[derive(Clone)]
struct Active { id: String, revision: u64, hwnd: usize, pid: u32, index: u32, count: u32, pos: PhysicalPosition<i32>, size: PhysicalSize<u32> }
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PptSource { pub id: String, pub name: String, pub url: String }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PptStatus { active: bool, id: String, index: u32, #[serde(default)] mode: String }

pub fn is_ppt(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "ppt" | "pptx" | "pps" | "ppsx"))
}
pub fn register(app: &AppHandle, id: String, path: PathBuf) -> Result<PptSource, String> {
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    if !is_ppt(&path) || !path.is_file() || !crate::video::valid_id(&id) { return Err("Chọn tệp PowerPoint hợp lệ.".into()); }
    let name = path.file_name().ok_or("Invalid PowerPoint filename")?.to_string_lossy().into_owned();
    let state = app.state::<PptStore>();
    let mut store = state.0.lock().map_err(|_| "PowerPoint state unavailable")?;
    if let Some(existing)=store.files.get(&id) {
        if existing==&path {return Ok(PptSource{id,name,url:String::new()});}
        return Err("Duplicate PowerPoint source".into());
    }
    if store.files.len() >= 256 { return Err("Đã đạt giới hạn tệp PowerPoint trong phiên.".into()); }
    store.files.insert(id.clone(), path);
    Ok(PptSource { id, name, url: String::new() })
}
fn source(store: &Store, id: &str) -> Result<String, String> {
    store.files.get(id).map(|p| {
        let path = p.to_string_lossy();
        // Office COM expects ordinary Win32 paths, not Rust's extended prefix.
        if let Some(unc) = path.strip_prefix(r"\\?\UNC\") { format!(r"\\{}",unc) }
        else if let Some(local) = path.strip_prefix(r"\\?\") { local.to_owned() }
        else { path.into_owned() }
    }).ok_or("Tệp PowerPoint chưa được chọn.".into())
}
pub fn validate(app: &AppHandle, id: &str) -> Result<(), String> {
    let state = app.state::<PptStore>();
    let store = state.0.lock().map_err(|_| "PowerPoint state unavailable")?;
    source(&store,id).map(|_| ())
}
fn require(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == "main" { Ok(()) } else { Err("Invalid PowerPoint caller".into()) }
}
#[cfg(windows)]
const PPT_BUSY: &str = "PowerPoint đang bận. Vui lòng thử lại sau giây lát.";
#[cfg(windows)]
fn is_busy(error: &str) -> bool { error == PPT_BUSY || error.contains("RPC_E_CALL_REJECTED") || error.contains("RPC_E_SERVERCALL_RETRYLATER") }

#[cfg(windows)]
fn request(store: &mut Store, q: Value) -> Result<Value, String> {
    if store.worker.is_none() { store.worker = Some(platform::Worker::new()?); }
    let result = store.worker.as_mut().unwrap().request(q);
    if store.worker.as_ref().is_some_and(|w| w.broken) {
        if let Some(active) = store.active.as_ref() { platform::hide(active); }
        store.worker.take();
    }
    result
}
#[cfg(not(windows))]
fn request(_: &mut Store, _: Value) -> Result<Value, String> { Err("PowerPoint yêu cầu Windows và Microsoft PowerPoint desktop.".into()) }

// Keep the dedicated audience surface above Office when the native show is lost.
#[cfg(windows)]
fn recover_static(app: &AppHandle, store: &mut Store, mut active: Active, reason: &str) -> Result<PptStatus,String> {
    if !crate::projection::is_current(app,active.revision) { return Ok(PptStatus::default()); }
    platform::cover(app);
    if active.hwnd != 0 { platform::hide(&active); }
    if store.worker.is_some() { let _ = request(store,json!({"op":"stop"})); }
    let path = source(store,&active.id)?;
    let data = request(store,json!({"op":"slide","id":active.id,"path":path,"index":active.index,"width":1920}))?;
    crate::projection::ppt_static_frame(app,active.revision,data["url"].as_str().ok_or("Không đọc được slide.")?,
        Some(format!("Đã chuyển sang slide tĩnh để giữ màn chiếu an toàn. {reason}")))?;
    active.hwnd = 0; active.pid = 0;
    let status = PptStatus { active:true,id:active.id.clone(),index:active.index,mode:"static".into() };
    store.active = Some(active);
    Ok(status)
}
#[tauri::command]
pub async fn ppt_pick(app: AppHandle, window: WebviewWindow, id: String) -> Result<Option<PptSource>, String> {
    require(&window)?;
    #[cfg(windows)]
    {
        let owner = window.hwnd().map_err(|e| e.to_string())?.0 as usize;
        let path = tauri::async_runtime::spawn_blocking(move || crate::video::pick_path(owner, true)).await.map_err(|e| e.to_string())??;
        if path.as_ref().is_some_and(|p|!is_ppt(p)){return Err("Không phải PowerPoint.".into());}
        tauri::async_runtime::spawn_blocking(move||path.map(|p|crate::video::import_path(&app,id,p).map(|s|PptSource{id:s.id,name:s.name,url:s.url})).transpose()).await.map_err(|e|e.to_string())?
    }
    #[cfg(not(windows))]
    { let _ = (app,id); Err("PowerPoint yêu cầu Windows.".into()) }
}
#[tauri::command]
pub async fn ppt_info(app: AppHandle, window: WebviewWindow, id: String) -> Result<Value, String> {
    require(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<PptStore>();
        let mut store = state.0.lock().map_err(|_| "PowerPoint state unavailable")?;
        let path = source(&store,&id)?;
        #[cfg(windows)]
        let restore_focus = platform::main_is_foreground(&app);
        let result = request(&mut store,json!({"op":"info","id":id,"path":path}));
        #[cfg(windows)]
        if restore_focus { platform::restore_main_focus(&app); }
        result
    }).await.map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn ppt_slide(app: AppHandle, window: WebviewWindow, id: String, index: u32, thumbnail: bool) -> Result<Value, String> {
    require(&window)?;
    if index == 0 { return Err("Invalid slide index".into()); }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<PptStore>();
        let mut store = state.0.lock().map_err(|_| "PowerPoint state unavailable")?;
        let path = source(&store,&id)?;
        #[cfg(windows)]
        let restore_focus = platform::main_is_foreground(&app);
        let result = request(&mut store,json!({"op":"slide","id":id,"path":path,"index":index,"width":if thumbnail {320} else {1280}}));
        #[cfg(windows)]
        if restore_focus { platform::restore_main_focus(&app); }
        #[cfg(windows)]
        if let Some(a) = store.active.as_ref() {
            if crate::projection::is_current(&app,a.revision) {
                if a.hwnd == 0 { platform::cover(&app); }
                else if platform::valid_target(a,a.pos,a.size) { platform::raise(a); }
                else { platform::cover(&app); }
            }
        }
        result
    }).await.map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn ppt_status(app: AppHandle, window: WebviewWindow) -> Result<PptStatus, String> {
    require(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<PptStore>();
        let mut store = state.0.try_lock().map_err(|_| "PowerPoint đang xử lý lệnh khác.")?;
        let Some(active) = store.active.clone() else { return Ok(PptStatus::default()); };
        if active.hwnd == 0 { return Ok(PptStatus { active:true, id:active.id, index:active.index, mode:"static".into() }); }
        #[cfg(windows)]
        {
            if !platform::valid_target(&active,active.pos,active.size) {
                return recover_static(&app,&mut store,active,"Cửa sổ Slide Show không còn hợp lệ.");
            }
            let status = request(&mut store,json!({"op":"state"})).and_then(|v| serde_json::from_value::<PptStatus>(v).map_err(|e|e.to_string()));
            match status {
                Ok(mut status) if status.active && status.id == active.id && status.index > 0 && status.index <= active.count && platform::valid_target(&active,active.pos,active.size) => {
                    if let Some(a) = store.active.as_mut() { a.index = status.index; }
                    platform::raise(&active);
                    status.mode = "native".into();
                    Ok(status)
                }
                Err(ref error) if is_busy(error) && platform::valid_target(&active,active.pos,active.size) => {
                    // Polling is best-effort; keep the last confirmed slide and animation.
                    Ok(PptStatus { active:true,id:active.id,index:active.index,mode:"native".into() })
                }
                _ => recover_static(&app,&mut store,active,"PowerPoint đã mất phiên Slide Show."),
            }
        }
        #[cfg(not(windows))]
        { Ok(PptStatus::default()) }
    }).await.map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn ppt_capture_live(app: AppHandle, window: WebviewWindow, token: String, revision: u64) -> Result<(),String> {
    require(&window)?;
    #[cfg(windows)]
    {
        let (hwnd,pid) = {
            let state=app.state::<PptStore>();
            let store=state.0.lock().map_err(|_| "PowerPoint state unavailable")?;
            let a=store.active.as_ref().filter(|a|a.revision==revision && a.hwnd!=0).ok_or("Slide Show chưa sẵn sàng.")?;
            if !platform::valid_target(a,a.pos,a.size) || !crate::projection::is_current(&app,revision) { return Err("Slide Show không còn hợp lệ.".into()); }
            (a.hwnd,a.pid)
        };
        crate::capture::start_session(app,token,hwnd,pid,true).await
    }
    #[cfg(not(windows))]
    { let _=(app,token,revision); Err("PowerPoint yêu cầu Windows.".into()) }
}
#[tauri::command]
pub async fn ppt_navigate(app: AppHandle, window: WebviewWindow, id: String, action: String, index: Option<u32>) -> Result<PptStatus, String> {
    require(&window)?;
    if !matches!(action.as_str(),"next"|"previous"|"goto") || (action=="goto" && index.unwrap_or(0)==0) { return Err("Invalid slide action".into()); }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<PptStore>();
        let mut store = state.0.lock().map_err(|_| "PowerPoint state unavailable")?;
        let active = store.active.clone().filter(|s| s.id == id).ok_or("PowerPoint chưa trình chiếu.")?;
        if active.hwnd == 0 {
            let index = match action.as_str() { "next" => active.index.saturating_add(1), "previous" => active.index.saturating_sub(1), _ => index.unwrap_or(active.index) }.clamp(1,active.count.max(1));
            let path = source(&store,&id)?;
            let data = request(&mut store,json!({"op":"slide","id":id,"path":path,"index":index,"width":1920}))?;
            #[cfg(windows)]
            if crate::projection::is_current(&app,active.revision) { platform::cover(&app); }
            crate::projection::ppt_static_frame(&app,active.revision,data["url"].as_str().ok_or("Không đọc được slide.")?,None)?;
            if let Some(a) = store.active.as_mut() { a.index = index; }
            return Ok(PptStatus { active:true,id,index,mode:"static".into() });
        }
        #[cfg(windows)]
        {
            let status = if platform::valid_target(&active,active.pos,active.size) {
                request(&mut store,json!({"op":"navigate","id":id,"action":action,"index":index}))
                    .and_then(|v| serde_json::from_value::<PptStatus>(v).map_err(|e|e.to_string()))
            } else { Err("Slide Show không còn hợp lệ.".into()) };
            match status {
                Ok(mut status) if status.active && status.id == id && status.index > 0 && status.index <= active.count && platform::valid_target(&active,active.pos,active.size) => {
                    if let Some(a) = store.active.as_mut() { a.index = status.index; }
                    platform::raise(&active);
                    status.mode = "native".into();
                    Ok(status)
                }
                Err(ref error) if is_busy(error) && platform::valid_target(&active,active.pos,active.size) => Err(PPT_BUSY.into()),
                _ => {
                    let mut fallback = active;
                    fallback.index = match action.as_str() { "next" => fallback.index.saturating_add(1), "previous" => fallback.index.saturating_sub(1), _ => index.unwrap_or(fallback.index) }.clamp(1,fallback.count.max(1));
                    recover_static(&app,&mut store,fallback,"Slide Show bị gián đoạn khi chuyển slide.")
                }
            }
        }
        #[cfg(not(windows))]
        { Ok(PptStatus::default()) }
    }).await.map_err(|e| e.to_string())?
}
pub fn stop(app: &AppHandle, revision: Option<u64>) {
    let state = app.state::<PptStore>();
    if let Ok(mut store) = state.0.lock() {
        if store.active.as_ref().is_some_and(|a| revision.is_none() || revision == Some(a.revision)) {
            let a = store.active.take().unwrap();
            #[cfg(windows)] platform::hide(&a);
            if a.hwnd != 0 { let _ = request(&mut store, json!({"op":"stop"})); }
        }
    };
}
pub fn start(app: &AppHandle, id: &str, revision: u64, index: u32, pos: PhysicalPosition<i32>, size: PhysicalSize<u32>, native_show: bool) -> Result<(), String> {
    #[cfg(not(windows))]
    { let _ = (app,id,revision,index,pos,size,native_show); Err("PowerPoint yêu cầu Windows.".into()) }
    #[cfg(windows)]
    {
        if !crate::projection::is_current(app, revision) { return Ok(()); }
        let state = app.state::<PptStore>();
        let mut store = state.0.lock().map_err(|_| "PowerPoint state unavailable")?;
        let path = source(&store,id)?;
        let count = request(&mut store,json!({"op":"info","id":id,"path":path}))?["count"].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32;
        if count == 0 { return Err("PowerPoint không có slide.".into()); }
        let index = index.clamp(1,count);
        // Stage a still behind the native show, used only for manual static mode or recovery.
        let backup = request(&mut store,json!({"op":"slide","id":id,"path":path,"index":index,"width":1920}))
            .and_then(|v| v["url"].as_str().map(str::to_owned).ok_or("Không đọc được slide.".into()));
        if let Ok(url) = &backup { let _ = crate::projection::ppt_static_frame(app,revision,url,None); }
        if !native_show {
            crate::projection::ppt_static_frame(app,revision,&backup?,None)?;
            platform::cover(app);
            store.active = Some(Active { id:id.into(),revision,hwnd:0,pid:0,index,count,pos,size });
            return Ok(());
        }
        if !crate::projection::is_current(app, revision) { return Ok(()); }
        let before = platform::show_windows();
        let result: Result<(), String> = (|| {
            let reply = request(&mut store,json!({"op":"start","id":id,"path":path,"index":index.max(1)}))?;
            let hint = reply["hwnd"].as_i64().unwrap_or(0) as usize;
            let (hwnd,pid) = platform::new_show(&before,hint,reply["name"].as_str().unwrap_or(""),reply["fullscreen"].as_bool().unwrap_or(false))?;
            if !crate::projection::is_current(app, revision) { return Err("Phiên trình chiếu đã thay đổi.".into()); }
            let active = Active { id:id.into(),revision,hwnd,pid,index,count,pos,size };
            if let Err(e) = platform::place(&active,pos,size) { platform::hide(&active); return Err(e); }
            store.active = Some(active);
            // PowerPoint may activate the slide window during Run. Return
            // keyboard focus to the control window without sending keystrokes.
            platform::restore_main_focus(app);
            Ok(())
        })();
        if let Err(reason) = result {
            if store.worker.is_some() { let _ = request(&mut store,json!({"op":"stop"})); }
            if !crate::projection::is_current(app, revision) { return Ok(()); }
            platform::restore_main_focus(app);
            // Recover using a freshly exported slide if the initial backup failed.
            let fallback = Active { id:id.into(),revision,hwnd:0,pid:0,index,count,pos,size };
            if let Ok(url) = backup {
                platform::cover(app);
                crate::projection::ppt_static_frame(app,revision,&url,
                    Some(format!("Đang chiếu slide tĩnh (không animation/video nhúng). {reason}")))?;
                store.active = Some(fallback);
            } else {
                recover_static(app,&mut store,fallback,&reason)?;
            }
            return Ok(());
        }
        Ok(())
    }
}
pub fn check_target(app: &AppHandle, pos: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> bool {
    #[cfg(windows)]
    {
        let state = app.state::<PptStore>();
        let Ok(store) = state.0.try_lock() else { return true; };
        if let Some(a) = &store.active {
            if a.hwnd == 0 { if crate::projection::is_current(app,a.revision) { platform::cover(app); } return true; }
            if !platform::valid_target(a,pos,size) { platform::cover(app); return false; }
        }
    }
    let _ = (app,pos,size);
    true
}
#[cfg(windows)]
mod platform {
    use super::*;
    use base64::Engine;
    use std::{io::{BufRead, BufReader, Write}, os::windows::process::CommandExt,
        process::{Child, ChildStdin, Command, Stdio}, sync::mpsc, thread, time::Duration};
    use windows_sys::Win32::{Foundation::{BOOL, HWND, LPARAM, RECT},
        UI::WindowsAndMessaging::{EnumWindows, GetAncestor, GetForegroundWindow, GetClassNameW, GetWindowTextW, IsWindowVisible, GA_ROOT, GetWindowThreadProcessId, GetWindowRect,
            SetWindowPos, ShowWindowAsync, IsWindow, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, SWP_NOACTIVATE, SW_HIDE}};
    pub struct Worker { pub broken: bool, child: Child, input: Option<ChildStdin>, output: mpsc::Receiver<String> }
    impl Worker {
        pub fn new() -> Result<Self,String> {
            let script = include_str!("powerpoint.ps1");
            let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
            let root = std::env::var_os("SystemRoot").ok_or("Không tìm thấy Windows.")?;
            let exe = PathBuf::from(root).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
            let mut child = Command::new(exe).args(["-NoLogo","-NoProfile","-NonInteractive","-STA","-EncodedCommand",&encoded])
                .creation_flags(0x08000000).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
                .spawn().map_err(|e| format!("Không chạy được PowerPoint COM: {e}"))?;
            let input = child.stdin.take().ok_or("Missing COM worker input")?;
            let stdout = child.stdout.take().ok_or("Missing COM worker output")?;
            let (tx,output) = mpsc::channel();
            thread::spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if tx.send(line).is_err() { break; }
                }
            });
            Ok(Self {broken:false,child,input:Some(input),output})
        }
        pub fn request(&mut self,q:Value) -> Result<Value,String> {
            let input = self.input.as_mut().ok_or("PowerPoint COM đã dừng.")?;
            if let Err(e) = writeln!(input,"{}",q).and_then(|_| input.flush()) {
                self.broken=true; return Err(e.to_string());
            }
            let line = match self.output.recv_timeout(Duration::from_secs(30)) {
                Ok(line) => line,
                Err(_) => { self.broken = true; return Err("PowerPoint không phản hồi; hãy kiểm tra hộp thoại Office.".into()); }
            };
            let v: Value = match serde_json::from_str(&line) {
                Ok(v) => v,
                Err(_) => { self.broken=true; return Err("Phản hồi COM không hợp lệ.".into()); }
            };
            if v["ok"].as_bool()==Some(true) { Ok(v["data"].clone()) }
            else if v["busy"].as_bool()==Some(true) { Err(PPT_BUSY.into()) }
            else { Err(v["error"].as_str().unwrap_or("PowerPoint COM thất bại.").to_string()) }
        }
    }
    impl Drop for Worker {
        fn drop(&mut self) {
            self.input.take(); // EOF lets the script close only our copies.
            // Allow the worker to finish without blocking application shutdown.
            let _ = self.child.try_wait();
        }
    }
    fn pid(hwnd:usize) -> u32 {
        let mut pid=0; unsafe { GetWindowThreadProcessId(hwnd as HWND,&mut pid); } pid
    }
    fn powerpoint(hwnd:usize) -> bool {
        let pid=pid(hwnd);
        pid != 0 && crate::inventory::is_powerpoint_process(pid)
    }
    fn class_name(hwnd:usize)->String {
        let mut buf=[0u16;256];
        let n=unsafe { GetClassNameW(hwnd as HWND,buf.as_mut_ptr(),buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
    fn title(hwnd:usize)->String {
        let mut buf=[0u16;1024];
        let n=unsafe { GetWindowTextW(hwnd as HWND,buf.as_mut_ptr(),buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
    fn screen_class(hwnd:usize)->bool { class_name(hwnd).eq_ignore_ascii_case("screenClass") }
    // Never promote an Office editor root (PPTFrameClass), even when it contains
    // a screenClass child or COM supplies its HWND. Only a standalone slide window.
    fn slideshow_window(hwnd:usize)->bool { root(hwnd)==hwnd && screen_class(hwnd) && powerpoint(hwnd) }
    unsafe extern "system" fn enumerate(hwnd:HWND, data:LPARAM) -> BOOL {
        if IsWindowVisible(hwnd)!=0 {
            (&mut *(data as *mut Vec<usize>)).push(hwnd as usize);
        }
        1
    }
    pub fn show_windows() -> Vec<usize> {
        let mut v=Vec::new();
        unsafe { EnumWindows(Some(enumerate),(&mut v as *mut Vec<usize>) as LPARAM); }
        v.retain(|&h|powerpoint(h)); v
    }
    fn root(hwnd:usize)->usize {
        if hwnd==0 { return 0; }
        unsafe { GetAncestor(hwnd as HWND,GA_ROOT) as usize }
    }
    pub fn new_show(before:&[usize], hint:usize, deck:&str, fullscreen:bool) -> Result<(usize,u32),String> {
        let hint=root(hint);
        let mut classes=Vec::new();
        // Office may create the top-level slide window asynchronously after Run.
        for _ in 0..100 {
            let visible=show_windows();
            // COM's explicit HWND is authoritative, but never move a previously
            // visible window or a process that is not PowerPoint.
            if hint != 0 && !before.contains(&hint) && visible.contains(&hint) && slideshow_window(hint) { return Ok((hint,pid(hint))); }
            for &h in &visible {
                if !before.contains(&h) {
                    let class = class_name(h);
                    if !class.is_empty() && !classes.contains(&class) && classes.len()<8 { classes.push(class); }
                }
            }
            let candidates:Vec<_>=visible.into_iter().filter(|h|!before.contains(h) && slideshow_window(*h)).collect();
            if candidates.len()==1 { return Ok((candidates[0],pid(candidates[0]))); }
            if candidates.len()>1 {
                let foreground=root(unsafe { GetForegroundWindow() as usize });
                let matching:Vec<_>=candidates.into_iter().filter(|h| !deck.is_empty() && title(*h).to_lowercase().contains(&deck.to_lowercase())).collect();
                if matching.len()==1 && matching[0]==foreground { return Ok((foreground,pid(foreground))); }
            }
            thread::sleep(Duration::from_millis(50));
        }
        let observed = if classes.is_empty() { "không có".into() } else { classes.join(", ") };
        Err(format!("Không nhận diện được cửa sổ Slide Show riêng của PowerPoint. COM fullscreen: {}; lớp cửa sổ mới: {}",fullscreen,observed))
    }
    fn still_same(a:&Active)->bool { unsafe { IsWindow(a.hwnd as HWND)!=0 && pid(a.hwnd)==a.pid && slideshow_window(a.hwnd) } }
    pub fn main_is_foreground(app:&AppHandle)->bool {
        app.get_webview_window("main").and_then(|w|w.hwnd().ok())
            .is_some_and(|h|root(unsafe { GetForegroundWindow() as usize })==h.0 as usize)
    }
    pub fn restore_main_focus(app:&AppHandle) {
        // Never steal focus from an unrelated application; only recover it from Office.
        let foreground = root(unsafe { GetForegroundWindow() as usize });
        if powerpoint(foreground) {
            if let Some(main) = app.get_webview_window("main") { let _ = main.set_focus(); }
        }
    }
    pub fn cover(app:&AppHandle) {
        if let Some(out) = app.get_webview_window("projection") {
            if let Ok(hwnd) = out.hwnd() {
                unsafe { SetWindowPos(hwnd.0 as HWND,HWND_TOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE); }
            }
        }
    }
    pub fn raise(a:&Active) {
        if still_same(a) { unsafe { SetWindowPos(a.hwnd as HWND,HWND_TOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE); } }
    }
    pub fn hide(a:&Active) { if still_same(a) { unsafe { ShowWindowAsync(a.hwnd as HWND,SW_HIDE); } } }
    pub fn valid_target(a:&Active,pos:PhysicalPosition<i32>,size:PhysicalSize<u32>)->bool {
        if !still_same(a) || unsafe { IsWindowVisible(a.hwnd as HWND)==0 } { return false; }
        matches_rect(a,pos,size)
    }
    fn matches_rect(a:&Active,pos:PhysicalPosition<i32>,size:PhysicalSize<u32>)->bool {
        let mut r:RECT=unsafe { std::mem::zeroed() };
        (unsafe { GetWindowRect(a.hwnd as HWND,&mut r) != 0 }) &&
            (r.left-pos.x).abs()<=2 && (r.top-pos.y).abs()<=2 &&
            ((r.right-r.left) as i64-size.width as i64).abs()<=2 &&
            ((r.bottom-r.top) as i64-size.height as i64).abs()<=2
    }
    pub fn place(a:&Active,pos:PhysicalPosition<i32>,size:PhysicalSize<u32>)->Result<(),String> {
        if !still_same(a) { return Err("Cửa sổ PowerPoint đã đóng.".into()); }
        // Native speaker mode is already borderless. Preserve its original style
        // and visibility; resizing/hiding Office's renderer can destroy its show.
        if valid_target(a,pos,size) { raise(a); return Ok(()); }
        let hwnd=a.hwnd as HWND;
        if unsafe { SetWindowPos(hwnd,HWND_TOPMOST,pos.x,pos.y,size.width as i32,size.height as i32,SWP_NOACTIVATE) }==0 {
            return Err("Không đặt được cửa sổ PowerPoint lên máy chiếu.".into());
        }
        for _ in 0..40 {
            if valid_target(a,pos,size) { raise(a); return Ok(()); }
            thread::sleep(Duration::from_millis(50));
        }
        Err("Cửa sổ PowerPoint không nằm đúng màn hình đã chọn.".into())
    }
}
