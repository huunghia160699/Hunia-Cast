//! Window-only Windows Graphics Capture. In-memory bounded JPEG frames;
//! no desktop fallback, no recording, no network service.
use std::{collections::HashMap, sync::{Arc, Mutex}, time::{Duration, Instant}};
use tauri::{AppHandle, Manager, WebviewWindow};

#[derive(Default)]
pub struct CaptureStore(Mutex<HashMap<String, Arc<Session>>>);
struct Session {
    hwnd: usize,
    pid: u32,
    owned_label: Option<String>,
    last_read: Mutex<Instant>,
    frame: Mutex<Latest>,
}
#[derive(Default)]
struct Latest { sequence: u32, jpeg: Arc<Vec<u8>>, error: Option<String>, closed: bool }

// Preserve pixel detail first: adjust compression before reducing resolution.
// Higher-resolution source windows may upgrade to 1440p only with sustained headroom.
#[cfg(any(windows,test))]
const PROFILES: [(usize,usize,u8); 4] = [(2560,1440,90),(1920,1080,90),(1920,1080,88),(1600,900,88)];
#[cfg(any(windows,test))]
struct CaptureQuality { level: usize, slow_frames: u16, fast_frames: u16 }
#[cfg(any(windows,test))]
impl Default for CaptureQuality {
    fn default() -> Self { Self { level:1,slow_frames:0,fast_frames:0 } }
}
#[cfg(any(windows,test))]
impl CaptureQuality {
    fn profile(&self) -> (usize,usize,u8) { PROFILES[self.level] }
    fn observe(&mut self, elapsed: Duration, width: usize, height: usize) {
        // Degrade compression or 1440p first. A 1080p frame only drops to
        // 900p after truly sustained overload, not a short encoding spike.
        let (budget,threshold) = if self.level == 2 { (45,45) } else { (34,30) };
        if elapsed > Duration::from_millis(budget) {
            self.slow_frames = self.slow_frames.saturating_add(1);
            self.fast_frames = 0;
            if self.slow_frames >= threshold && self.level + 1 < PROFILES.len() {
                self.level += 1;
                self.slow_frames = 0;
            }
        } else if elapsed < Duration::from_millis(18) {
            self.fast_frames = self.fast_frames.saturating_add(1);
            self.slow_frames = 0;
            if self.fast_frames >= 120 && self.level > 0 {
                // Never increase the pixel cap if the source already fits at 1080p.
                if self.level != 1 || width > 1920 || height > 1080 { self.level -= 1; }
                self.fast_frames = 0;
            }
        } else { self.slow_frames = 0; self.fast_frames = 0; }
    }
}

fn session(app: &AppHandle, token: &str) -> Result<Arc<Session>, String> {
    if !crate::video::valid_id(token) { return Err("Invalid capture token".into()); }
    app.state::<CaptureStore>().0.lock().map_err(|_| "Capture store unavailable")?
        .get(token).cloned().ok_or("Phiên xem cửa sổ đã kết thúc. Chọn lại ứng dụng.".into())
}

pub fn validate(app: &AppHandle, token: &str) -> Result<(), String> {
    let s = session(app, token)?;
    validate_website(&app,s.as_ref())?;
    platform::visible(s.hwnd, s.pid, s.owned_label.is_some())?;
    let mut last = s.last_read.lock().map_err(|_| "Capture state unavailable")?;
    *last = Instant::now();
    let frame = s.frame.lock().map_err(|_| "Capture frame unavailable")?;
    if let Some(error) = &frame.error { return Err(error.clone()); }
    if frame.closed || frame.jpeg.is_empty() { return Err("Chưa nhận được hình ảnh cửa sổ. Hãy thử lại.".into()); }
    Ok(())
}

#[tauri::command]
pub async fn window_capture_start(app: AppHandle, window: WebviewWindow, token: String, id: String, pid: u32) -> Result<(), String> {
    if window.label() != "main" || !crate::video::valid_id(&token) { return Err("Invalid capture request".into()); }
    let hwnd = usize::from_str_radix(&id, 16).map_err(|_| "Invalid window ID")?;
    start_session(app,token,hwnd,pid,false).await
}

// The PPT backend supplies a verified, owned Slide Show HWND. No arbitrary
// renderer-provided HWND can use this exemption from application inventory.
pub async fn start_session(app: AppHandle, token: String, hwnd: usize, pid: u32, verified_ppt: bool) -> Result<(), String> {
    start_internal(app,token,hwnd,pid,verified_ppt,None).await
}
#[cfg(windows)]
pub async fn start_website(app:AppHandle,token:String,source:WebviewWindow)->Result<(),String>{
    if !source.label().starts_with("website-"){return Err("Invalid website capture".into());}
    let hwnd=source.hwnd().map_err(|e|e.to_string())?.0 as usize;
    let label=source.label().to_owned();
    start_internal(app,token,hwnd,std::process::id(),true,Some(label)).await
}
fn validate_website(app:&AppHandle,s:&Session)->Result<(),String>{
    #[cfg(windows)]
    if let Some(label)=&s.owned_label{
        let hwnd=app.get_webview_window(label).and_then(|w|w.hwnd().ok()).map(|h|h.0 as usize);
        if hwnd!=Some(s.hwnd){return Err("Website đã đóng.".into());}
    }
    let _=(app,s);Ok(())
}
pub fn close_website(app:&AppHandle,label:&str){
    if let Ok(mut map)=app.state::<CaptureStore>().0.lock(){
        map.retain(|_,s|{if s.owned_label.as_deref()==Some(label){if let Ok(mut f)=s.frame.lock(){f.closed=true;}false}else{true}});
    }
}
async fn start_internal(app:AppHandle,token:String,hwnd:usize,pid:u32,verified_ppt:bool,owned_label:Option<String>)->Result<(),String>{
    if !crate::video::valid_id(&token) { return Err("Invalid capture token".into()); }
    let s = Arc::new(Session { hwnd, pid, owned_label, last_read: Mutex::new(Instant::now()), frame: Mutex::new(Latest::default()) });
    {
        let store = app.state::<CaptureStore>();
        let mut registry = store.0.lock().map_err(|_| "Capture store unavailable")?;
        registry.retain(|_, session| session.last_read.lock().is_ok_and(|t| t.elapsed() < Duration::from_secs(8)) &&
            session.frame.lock().is_ok_and(|f| !f.closed));
        if registry.len() >= 6 { return Err("Đang mở quá nhiều nguồn. Hãy đợi vài giây.".into()); }
        if registry.contains_key(&token) { return Err("Duplicate capture token".into()); }
        registry.insert(token.clone(), s.clone());
    }
    let result = tauri::async_runtime::spawn_blocking(move || platform::start(s,verified_ppt)).await.map_err(|e| e.to_string())?;
    if result.is_err() {
        if let Ok(mut registry) = app.state::<CaptureStore>().0.lock() { registry.remove(&token); }
    }
    result
}

// A binary IPC response: little-endian u32 sequence followed by JPEG bytes.
// An empty response means there is no newer frame. No base64 or persistent files.
#[tauri::command]
pub async fn window_capture_frame(app: AppHandle, window: WebviewWindow, token: String, after: u32) -> Result<tauri::ipc::Response, String> {
    if !matches!(window.label(), "main" | "projection") { return Err("Invalid capture reader".into()); }
    let s = session(&app, &token)?;
    *s.last_read.lock().map_err(|_| "Capture state unavailable")? = Instant::now();
    validate_website(&app,s.as_ref())?;
    platform::visible(s.hwnd, s.pid, s.owned_label.is_some())?;
    // Clone the Arc, not the frame bytes, under the lock. Readers must never
    // hold up the WGC producer while copying data into their IPC response.
    let (sequence,jpeg) = {
        let f = s.frame.lock().map_err(|_| "Capture frame unavailable")?;
        if let Some(error) = &f.error { return Err(error.clone()); }
        if f.closed { return Err("Cửa sổ đã đóng. Chọn lại nguồn.".into()); }
        if f.jpeg.is_empty() || f.sequence == after { return Ok(tauri::ipc::Response::new(Vec::<u8>::new())); }
        (f.sequence,Arc::clone(&f.jpeg))
    };
    let mut bytes = Vec::with_capacity(4 + jpeg.len());
    bytes.extend_from_slice(&sequence.to_le_bytes());
    bytes.extend_from_slice(&jpeg);
    Ok(tauri::ipc::Response::new(bytes))
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    pub fn visible(_: usize, _: u32, _: bool) -> Result<(), String> { Err("Chỉ hỗ trợ thu hình cửa sổ trên Windows.".into()) }
    pub fn start(_: Arc<Session>, _: bool) -> Result<(), String> { visible(0, 0,false) }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::{IsWindow, IsWindowVisible, IsIconic, GetWindowThreadProcessId}};
    use windows_capture::{
        capture::{Context, GraphicsCaptureApiHandler}, frame::Frame,
        graphics_capture_api::{GraphicsCaptureApi, InternalCaptureControl},
        settings::{ColorFormat, CursorCaptureSettings, DrawBorderSettings, SecondaryWindowSettings,
            MinimumUpdateIntervalSettings, DirtyRegionSettings, Settings},
        window::Window,
    };
    use jpeg_encoder::{Encoder, ColorType};

    fn same_window(hwnd: usize, pid: u32, allow_own:bool) -> bool {
        let mut actual = 0;
        unsafe { IsWindow(hwnd as HWND) != 0 && GetWindowThreadProcessId(hwnd as HWND, &mut actual) != 0 && actual == pid && (allow_own || pid != std::process::id()) }
    }
    pub fn visible(hwnd: usize, pid: u32, allow_own:bool) -> Result<(), String> {
        if !same_window(hwnd, pid, allow_own) { return Err("Cửa sổ đã đóng. Chọn lại nguồn.".into()); }
        if unsafe { IsIconic(hwnd as HWND) != 0 || IsWindowVisible(hwnd as HWND) == 0 } {
            return Err("Cửa sổ đang thu nhỏ hoặc ẩn. Hãy khôi phục cửa sổ.".into());
        }
        Ok(())
    }
    const FRAME_INTERVAL: Duration = Duration::from_millis(32);
    struct Handler {
        session: Arc<Session>, last_frame: Instant,
        rgb: Vec<u8>, quality: CaptureQuality,
    }
    type CaptureError = Box<dyn std::error::Error + Send + Sync>;
    impl GraphicsCaptureApiHandler for Handler {
        type Flags = Arc<Session>;
        type Error = CaptureError;
        fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
            Ok(Self { session: ctx.flags, last_frame: Instant::now() - Duration::from_secs(1),
                rgb:Vec::new(),quality:CaptureQuality::default() })
        }
        fn on_frame_arrived(&mut self, frame: &mut Frame<'_>, control: InternalCaptureControl) -> Result<(), Self::Error> {
            if !same_window(self.session.hwnd, self.session.pid,self.session.owned_label.is_some()) { control.stop(); return Ok(()); }
            if visible(self.session.hwnd, self.session.pid,self.session.owned_label.is_some()).is_err() || self.last_frame.elapsed() < FRAME_INTERVAL { return Ok(()); }
            self.last_frame = Instant::now();
            // Only sample the selected WGC surface. Preserve source detail up to 1440p,
            // never upscale smaller windows; drop frames rather than queue them.
            let mut buffer = frame.buffer()?;
            let width = buffer.width() as usize;
            let height = buffer.height() as usize;
            if width == 0 || height == 0 || width > 16384 || height > 16384 { return Ok(()); }
            let pitch = buffer.row_pitch() as usize;
            let raw = buffer.as_raw_buffer();
            if pitch < width * 4 || raw.len() < pitch.saturating_mul(height - 1) + width * 4 { return Ok(()); }
            let (max_w,max_h,jpeg_quality) = self.quality.profile();
            let scale = (max_w as f64 / width as f64).min(max_h as f64 / height as f64).min(1.0);
            let w = ((width as f64 * scale).round() as usize).max(1);
            let h = ((height as f64 * scale).round() as usize).max(1);
            // Reuse one buffer. Full-size frames take the cheap contiguous-row
            // path; only oversized or slow frames need resampling.
            self.rgb.clear();
            self.rgb.reserve(w * h * 3);
            if w == width && h == height {
                for y in 0..height {
                    let row = &raw[y*pitch..y*pitch+width*4];
                    for pixel in row.chunks_exact(4) {
                        self.rgb.extend_from_slice(&[pixel[2],pixel[1],pixel[0]]);
                    }
                }
            } else {
                for y in 0..h {
                    let row = &raw[(y*height/h)*pitch..(y*height/h)*pitch+width*4];
                    for x in 0..w {
                        let i = (x*width/w)*4;
                        self.rgb.extend_from_slice(&[row[i+2],row[i+1],row[i]]);
                    }
                }
            }
            let mut jpeg = Vec::new();
            Encoder::new(&mut jpeg, jpeg_quality).encode(&self.rgb, w as u16, h as u16, ColorType::Rgb)?;
            self.quality.observe(self.last_frame.elapsed(),width,height);
            if let Ok(mut latest) = self.session.frame.lock() {
                latest.sequence = latest.sequence.wrapping_add(1).max(1);
                latest.jpeg = Arc::new(jpeg);
                latest.error = None;
            }
            Ok(())
        }
        fn on_closed(&mut self) -> Result<(), Self::Error> {
            if let Ok(mut f) = self.session.frame.lock() { f.closed = true; f.jpeg = Arc::default(); }
            Ok(())
        }
    }
    pub fn start(session: Arc<Session>, verified_ppt: bool) -> Result<(), String> {
        visible(session.hwnd, session.pid,session.owned_label.is_some())?;
        if !verified_ppt && !crate::inventory::is_listed_window(session.hwnd, session.pid) {
            return Err("Nguồn không phải cửa sổ ứng dụng hợp lệ.".into());
        }
        let target = Window::from_raw_hwnd(session.hwnd as _);
        let secondary = if GraphicsCaptureApi::is_secondary_windows_supported().unwrap_or(false) {
            SecondaryWindowSettings::Exclude
        } else { SecondaryWindowSettings::Default };
        let settings = Settings::new(target, CursorCaptureSettings::Default, DrawBorderSettings::Default,
            secondary, MinimumUpdateIntervalSettings::Default, DirtyRegionSettings::Default,
            ColorFormat::Bgra8, session.clone());
        let capture = Handler::start_free_threaded(settings).map_err(|e| format!("Không thu được cửa sổ: {e}"))?;
        std::thread::spawn(move || {
            // A preview and a live output may share a session. When neither is
            // consuming frames (including after Stop/switch), release WGC.
            loop {
                std::thread::sleep(Duration::from_millis(200));
                if capture.is_finished() || session.frame.lock().map_or(true,|f|f.closed) || !same_window(session.hwnd, session.pid,session.owned_label.is_some()) ||
                    session.last_read.lock().map_or(true, |t| t.elapsed() > Duration::from_secs(5)) { break; }
                if visible(session.hwnd, session.pid,session.owned_label.is_some()).is_err() {
                    if let Ok(mut f) = session.frame.lock() { f.jpeg = Arc::default(); }
                }
            }
            let _ = capture.stop();
            if let Ok(mut f) = session.frame.lock() { f.closed = true; f.jpeg = Arc::default(); }
        });
        Ok(())
    }
}


#[cfg(test)]
mod quality_tests {
    use super::*;
    #[test]
    fn starts_at_sharp_full_hd_and_ignores_transient_load() {
        let mut q = CaptureQuality::default();
        assert_eq!(q.profile(),(1920,1080,90));
        for _ in 0..10 { q.observe(Duration::from_millis(50),1920,1080); }
        q.observe(Duration::from_millis(20),1920,1080);
        assert_eq!(q.profile(),(1920,1080,90));
    }
    #[test]
    fn degrades_compression_first_and_preserves_1080_under_moderate_load() {
        let mut q = CaptureQuality::default();
        for _ in 0..30 { q.observe(Duration::from_millis(40),1920,1080); }
        assert_eq!(q.profile(),(1920,1080,88));
        for _ in 0..150 { q.observe(Duration::from_millis(40),1920,1080); }
        assert_eq!(q.profile(),(1920,1080,88));
        for _ in 0..45 { q.observe(Duration::from_millis(50),1920,1080); }
        assert_eq!(q.profile(),(1600,900,88));
    }
    #[test]
    fn upgrades_only_after_headroom_with_larger_source() {
        let mut q = CaptureQuality::default();
        for _ in 0..120 { q.observe(Duration::from_millis(12),1920,1080); }
        assert_eq!(q.profile(),(1920,1080,90));
        for _ in 0..120 { q.observe(Duration::from_millis(12),2560,1440); }
        assert_eq!(q.profile(),(2560,1440,90));
    }
}
