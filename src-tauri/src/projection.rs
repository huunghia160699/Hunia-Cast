//! Dedicated fullscreen output for local still images, videos and test patterns.
use serde::{Deserialize, Serialize};
use std::{sync::Mutex, thread, time::Duration};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const LABEL: &str = "projection";
const MAX_IMAGE_URL: usize = 24 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    kind: String,
    data_url: Option<String>,
    fit: String,
    volume: Option<f64>,
    slide: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ppt_image: Option<String>,
    #[serde(default = "ppt_native_default")]
    ppt_native: bool,
    #[serde(default)]
    cue_id: Option<String>,
    #[serde(default)]
    sink_id: Option<String>,
}
fn ppt_native_default() -> bool { true }
impl Frame {
    fn validate(&self) -> Result<(), String> {
        if self.sink_id.as_ref().is_some_and(|s|s.len()>4096) {return Err("Invalid audio device".into());}
        if self.cue_id.as_ref().is_some_and(|id| !crate::video::valid_id(id)) { return Err("Invalid cue ID".into()); }
        if self.volume.is_some_and(|v| !v.is_finite() || !(0.0..=1.0).contains(&v)) { return Err("Invalid video volume".into()); }
        if !matches!(self.fit.as_str(), "contain" | "cover") { return Err("Invalid fit mode".into()); }
        match self.kind.as_str() {
            "test" | "black" if self.data_url.is_none() => Ok(()),
            "ppt" if self.slide.unwrap_or(0) > 0 && self.data_url.as_deref().is_some_and(crate::video::valid_id) => Ok(()),
            "video" | "window" if self.data_url.as_deref().is_some_and(crate::video::valid_id) => Ok(()),
            "image" => {
                let u = self.data_url.as_deref().ok_or("Missing image")?;
                if u.len() > MAX_IMAGE_URL { return Err("Ảnh quá lớn. Hãy chọn ảnh dưới 16 MB.".into()); }
                if !["data:image/png;base64,", "data:image/jpeg;base64,", "data:image/webp;base64,", "data:image/gif;base64,", "data:image/bmp;base64,"].iter().any(|p| u.starts_with(*p) && u.len() > p.len()) {
                    return Err("Chỉ hỗ trợ PNG, JPG, WebP, GIF và BMP.".into());
                }
                Ok(())
            }
            _ => Err("Invalid projection source".into()),
        }
    }
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputFrame { revision: u64, frame: Frame }
#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Status { active: bool, ready: bool, display_id: Option<String>, kind: Option<String>, error: Option<String>, video: Option<VideoPlayback>, video_url: Option<String>, presented_revision: Option<u64>, cue_id: Option<String>, ppt_id: Option<String> }
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VideoPlayback { revision: u64, time: f64, duration: f64, paused: bool, volume: f64, ended: bool, error: Option<String> }
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct VideoControl { revision: u64, action: String, value: Option<f64> }
#[derive(Default)]
pub struct Projection { revision: u64, display: Option<String>, frame: Option<Frame>, presented: Option<OutputFrame>, ready: bool, error: Option<String>, video: Option<VideoPlayback> }
pub type ProjectionState = Mutex<Projection>;
fn lock(app: &AppHandle) -> tauri::State<'_, ProjectionState> { app.state::<ProjectionState>() }
fn require(window: &WebviewWindow, label: &str) -> Result<(), String> {
    if window.label() != label { Err("Invalid projection window".into()) } else { Ok(()) }
}
fn monitor_bounds(app: &AppHandle, id: &str) -> Result<(PhysicalPosition<i32>, PhysicalSize<u32>), String> {
    let primary = app.primary_monitor().map_err(|e| e.to_string())?.ok_or("Không xác định được màn hình chính.")?;
    for m in app.available_monitors().map_err(|e| e.to_string())? {
        let p = m.position(); let s = m.size();
        let key = format!("{}:{}:{}:{}", p.x, p.y, s.width, s.height);
        if key == id && (primary.position() != p || primary.size() != s) {
            return Ok((*p, *s));
        }
    }
    Err("Không tìm thấy màn hình phụ. Hãy kết nối và chọn chế độ Extend.".into())
}
fn clear(app: &AppHandle) {
    let revision = if let Ok(mut state) = lock(app).lock() {
        state.revision = state.revision.wrapping_add(1);
        state.display = None; state.frame = None; state.presented = None; state.ready = false; state.error = None; state.video = None;
        Some(state.revision)
    } else { None };
    crate::powerpoint::stop(app, None);
    if let Some(w) = app.get_webview_window(LABEL) { let _ = w.hide(); }
    if let Some(revision) = revision { let _ = app.emit_to(LABEL, "projection-cleared", revision); }
}
fn window_on_monitor(app: &AppHandle, window: &WebviewWindow, id: &str) -> Result<(), String> {
    let (pos, size) = monitor_bounds(app, id)?;
    let actual = window.current_monitor().map_err(|e| e.to_string())?
        .ok_or("Windows chưa xác định được màn hình của cửa sổ chiếu.")?;
    if actual.position() != &pos || actual.size() != &size {
        let p = actual.position(); let s = actual.size();
        return Err(format!("Cửa sổ chưa nằm trên máy chiếu đã chọn. Đích ({}, {}) {}×{}; hiện tại ({}, {}) {}×{}.", pos.x, pos.y, size.width, size.height, p.x, p.y, s.width, s.height));
    }
    Ok(())
}
fn output_on_target(app: &AppHandle, window: &WebviewWindow, id: &str) -> Result<(), String> {
    window_on_monitor(app, window, id)?;
    if !window.is_fullscreen().map_err(|e| e.to_string())? {
        return Err("Windows chưa chuyển cửa sổ máy chiếu sang chế độ toàn màn hình.".into());
    }
    Ok(())
}
fn wait_until(mut check: impl FnMut() -> Result<(), String>) -> Result<(), String> {
    // Tauri/Win32 queue position/DPI/fullscreen messages asynchronously.
    // Do not compare the first rectangle returned immediately after a resize.
    let mut last_error = String::new();
    for _ in 0..30 {
        match check() { Ok(()) => return Ok(()), Err(e) => last_error = e }
        thread::sleep(Duration::from_millis(50));
    }
    Err(last_error)
}
pub fn is_current(app: &AppHandle, revision: u64) -> bool {
    lock(app).lock().is_ok_and(|p| p.revision == revision && p.display.is_some())
}
// Only the PowerPoint backend can publish a fallback slide. Keep the
// current projection revision and reject writes from stopped/switched decks.
pub fn ppt_static_frame(app: &AppHandle, revision: u64, url: &str, notice: Option<String>) -> Result<(), String> {
    if !url.starts_with("data:image/png;base64,") || url.len() > MAX_IMAGE_URL { return Err("Ảnh slide không hợp lệ.".into()); }
    {
        let state = lock(app);
        let mut p = state.lock().map_err(|_| "Projection state unavailable")?;
        if p.revision != revision || !p.ready { return Err("Phiên trình chiếu đã thay đổi.".into()); }
        let f = p.presented.as_mut().filter(|f| f.revision == revision && f.frame.kind == "ppt").ok_or("Không còn chiếu PowerPoint.")?;
        f.frame.ppt_image = Some(url.into());
        if notice.is_some() { p.error = notice; }
    }
    let payload=serde_json::json!({"revision":revision,"url":url});
    let result=app.emit_to(LABEL,"ppt-static-frame",&payload).map_err(|e| e.to_string());
    let _=app.emit_to("main","ppt-static-frame",&payload);
    result
}
fn fail_output(app: &AppHandle, revision: u64, message: String) {
    let next = {
        let state = lock(app);
        let Ok(mut p) = state.lock() else { return; };
        if p.revision != revision { return; }
        p.revision = p.revision.wrapping_add(1);
        p.display = None; p.frame = None; p.presented = None; p.ready = false; p.error = Some(message); p.video = None;
        p.revision
    };
    crate::powerpoint::stop(app, None);
    if let Some(w) = app.get_webview_window(LABEL) { let _ = w.hide(); }
    let _ = app.emit_to(LABEL, "projection-cleared", next);
    crate::dev_sync::release_projection();
}

#[tauri::command]
pub async fn projection_start(app: AppHandle, window: WebviewWindow, display_id: String, mut frame: Frame) -> Result<(), String> {
    require(&window, "main")?;
    if !cfg!(windows) { return Err("Pilot projection requires Windows.".into()); }
    frame.validate()?;
    frame.ppt_image = None;
    if frame.kind == "ppt" {
        crate::powerpoint::validate(&app, frame.data_url.as_deref().ok_or("Missing PowerPoint")?)?;
    }
    if frame.kind == "window" {
        crate::capture::validate(&app, frame.data_url.as_deref().ok_or("Missing capture")?)?;
    }
    if frame.kind == "video" {
        frame.data_url = Some(crate::video::source_url(&app, frame.data_url.as_deref().ok_or("Missing video")?)?);
    }
    let (pos, size) = monitor_bounds(&app, &display_id)?;
    crate::dev_sync::hold_projection()?;
    // A source change on the same monitor must never conceal or resize the
    // fullscreen audience window. Keep its last frame visible during decoding.
    if let Some(out) = app.get_webview_window(LABEL) {
        let reuse = {
            let state = lock(&app);
            let p = state.lock().map_err(|_| "Projection state unavailable")?;
            p.ready && p.display.as_deref() == Some(display_id.as_str())
        };
        if reuse {
            // If the monitor is temporarily unavailable, report the problem;
            // never fall back to hiding a still-active output during a swap.
            output_on_target(&app, &out, &display_id)?;
            if !out.is_visible().map_err(|e| e.to_string())? {
                return Err("Cửa sổ trình chiếu không còn hiển thị. Hãy dừng và chiếu lại.".into());
            }
            let revision = {
                let state = lock(&app);
                let mut p = state.lock().map_err(|_| "Projection state unavailable")?;
                if !p.ready || p.display.as_deref() != Some(display_id.as_str()) {
                    return Err("Màn hình đầu ra đã thay đổi. Hãy thử lại.".into());
                }
                p.revision = p.revision.wrapping_add(1);
                p.frame = Some(frame);
                p.error = None;
                p.revision
            };
            if let Err(e) = app.emit_to(LABEL, "projection-changed", revision) {
                let state = lock(&app);
                if let Ok(mut p) = state.lock() {
                    if p.revision == revision { p.frame = None; }
                };
                return Err(e.to_string());
            }
            return Ok(());
        }
    }

    // Clear the previous state before repositioning. The status poll must not
    // invalidate a new session while the window is still being created.
    clear(&app);
    let result = (|| -> Result<(), String> {
        let out = if let Some(w) = app.get_webview_window(LABEL) { w } else {
            let builder = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html".into()))
                .title("Hunia Cast Output").visible(false).decorations(false)
                .resizable(true).skip_taskbar(true).always_on_top(true).focused(false);
            #[cfg(windows)]
            let builder = builder.additional_browser_args("--autoplay-policy=no-user-gesture-required");
            builder.build().map_err(|e| e.to_string())?
        };
        out.set_fullscreen(false).map_err(|e| e.to_string())?;
        wait_until(|| {
            if out.is_fullscreen().map_err(|e| e.to_string())? {
                Err("Đang thoát chế độ toàn màn hình cũ.".into())
            } else { Ok(()) }
        })?;
        out.set_resizable(true).map_err(|e| e.to_string())?;
        // Move a small hidden window into the center of the physical target first.
        // The OS then chooses the corresponding monitor for borderless fullscreen.
        let w = size.width.min(640); let h = size.height.min(480);
        let center = PhysicalPosition::new(pos.x + ((size.width - w) / 2) as i32, pos.y + ((size.height - h) / 2) as i32);
        out.set_size(PhysicalSize::new(w, h)).map_err(|e| e.to_string())?;
        out.set_position(center).map_err(|e| e.to_string())?;
        wait_until(|| window_on_monitor(&app, &out, &display_id))?;
        out.set_fullscreen(true).map_err(|e| e.to_string())?;
        wait_until(|| output_on_target(&app, &out, &display_id))?;
        let revision = {
            let state = lock(&app);
            let mut p = state.lock().map_err(|_| "Projection state unavailable")?;
            p.revision = p.revision.wrapping_add(1);
            p.display = Some(display_id.clone()); p.frame = Some(frame); p.ready = false;
            p.revision
        };
        app.emit_to(LABEL, "projection-changed", revision).map_err(|e| e.to_string())?;
        Ok(())
    })();
    if result.is_err() { clear(&app); crate::dev_sync::release_projection(); }
    result
}

#[tauri::command]
pub fn projection_frame(app: AppHandle, window: WebviewWindow) -> Result<Option<OutputFrame>, String> {
    require(&window, LABEL)?;
    let state = lock(&app); let p = state.lock().map_err(|_| "Projection state unavailable")?;
    Ok(p.frame.clone().map(|frame| OutputFrame { revision: p.revision, frame }).or_else(|| p.presented.clone()))
}

// Controller reads the acknowledged frame, never a pending source.
#[tauri::command]
pub fn projection_live_frame(app: AppHandle, window: WebviewWindow) -> Result<Option<OutputFrame>, String> {
    require(&window, "main")?;
    let state=lock(&app); let p=state.lock().map_err(|_| "Projection state unavailable")?;
    Ok(if p.ready { p.presented.clone() } else { None })
}

#[tauri::command]
pub async fn projection_ready(app: AppHandle, window: WebviewWindow, revision: u64) -> Result<(), String> {
    require(&window, LABEL)?;
    let id = {
        let state = lock(&app);
        let p = state.lock().map_err(|_| "Projection state unavailable")?;
        if p.revision != revision || p.frame.is_none() { return Ok(()); }
        let Some(id) = p.display.clone() else { return Ok(()); }; id
    };
    if let Err(e) = wait_until(|| output_on_target(&app, &window, &id)) {
        fail_output(&app, revision, e.clone()); return Err(e);
    }
    let (frame, old_ppt) = {
        let state = lock(&app);
        let mut p = state.lock().map_err(|_| "Projection state unavailable")?;
        if p.revision != revision || p.display.as_deref() != Some(id.as_str()) { return Ok(()); }
        if p.frame.is_none() { return Ok(()); }
        // The Tauri output is already painted (black for PPT) before the
        // native slideshow is allowed to appear above it.
        if !p.ready { window.show().map_err(|e| e.to_string())?; }
        let frame = p.frame.take().unwrap();
        let old_ppt = p.presented.as_ref().filter(|f| f.frame.kind == "ppt").map(|f| f.revision);
        p.video = if frame.kind == "video" { Some(VideoPlayback { revision, paused: true, volume: frame.volume.unwrap_or(1.0), ..VideoPlayback::default() }) } else { None };
        p.presented = Some(OutputFrame { revision, frame: frame.clone() });
        p.ready = true;
        (frame, old_ppt)
    };
    if old_ppt.is_some() || frame.kind == "ppt" {
        let handle = app.clone();
        let output_id = id.clone();
        let result = tauri::async_runtime::spawn_blocking(move || {
            if let Some(old) = old_ppt { crate::powerpoint::stop(&handle, Some(old)); }
            if frame.kind != "ppt" || !is_current(&handle, revision) { return Ok(()); }
            let (pos, size) = monitor_bounds(&handle, &output_id)?;
            crate::powerpoint::start(&handle, frame.data_url.as_deref().ok_or("Missing PowerPoint")?, revision, frame.slide.unwrap_or(1), pos, size, frame.ppt_native)?;
            if !is_current(&handle, revision) { crate::powerpoint::stop(&handle, Some(revision)); }
            Ok::<(), String>(())
        }).await.map_err(|e| e.to_string())?;
        if let Err(error) = result {
            let state = lock(&app);
            let mut p = state.lock().map_err(|_| "Projection state unavailable")?;
            if p.revision == revision {
                p.error = Some(error);
                if let Some(f) = p.presented.as_mut() { f.frame.kind = "black".into(); f.frame.data_url = None; f.frame.cue_id = None; f.frame.ppt_image = None; }
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub fn projection_rejected(app: AppHandle, window: WebviewWindow, revision: u64) -> Result<(), String> {
    require(&window, LABEL)?;
    let state = lock(&app);
    let mut p = state.lock().map_err(|_| "Projection state unavailable")?;
    if p.revision != revision || p.frame.is_none() { return Ok(()); }
    p.frame = None;
    p.revision = p.revision.wrapping_add(1);
    if !p.ready { p.display = None; crate::dev_sync::release_projection(); }
    p.error = Some("Không đọc được nội dung mới. Nếu đang trình chiếu, nội dung cũ vẫn được giữ nguyên.".into());
    Ok(())
}

#[tauri::command]
pub fn projection_status(app: AppHandle, window: WebviewWindow) -> Result<Status, String> {
    require(&window, "main")?;
    let (revision, display, ready, kind, error, video, video_url, presented_revision, cue_id, ppt_id) = {
        let state = lock(&app); let mut p = state.lock().map_err(|_| "Projection state unavailable")?;
        let kind = p.presented.as_ref().map(|f| f.frame.kind.clone())
            .or_else(|| p.frame.as_ref().map(|f| f.kind.clone()));
        let video_url = p.presented.as_ref().filter(|f| f.frame.kind == "video").and_then(|f| f.frame.data_url.clone());
        let presented_revision=p.presented.as_ref().map(|f|f.revision);
        let cue_id=p.presented.as_ref().and_then(|f|f.frame.cue_id.clone());
        let ppt_id=p.presented.as_ref().filter(|f|f.frame.kind=="ppt").and_then(|f|f.frame.data_url.clone());
        (p.revision, p.display.clone(), p.ready, kind, p.error.take(), p.video.clone(), video_url, presented_revision, cue_id, ppt_id)
    };
    let Some(id) = display else { return Ok(Status { error, ..Status::default() }); };
    let valid = app.get_webview_window(LABEL).is_some_and(|w| monitor_bounds(&app, &id).is_ok() && (!ready || output_on_target(&app, &w, &id).is_ok()));
    if !valid {
        let message = "Màn hình đầu ra đã thay đổi hoặc mất kết nối. Đã dừng trình chiếu.";
        fail_output(&app, revision, message.into());
        return Ok(Status { error: Some(message.into()), ..Status::default() });
    }
    if kind.as_deref() == Some("ppt") {
        if let Ok((pos,size)) = monitor_bounds(&app,&id) {
            if !crate::powerpoint::check_target(&app,pos,size) {
                // The PPT poll recovers the current slide; never clear the audience
                // surface or expose Office while that recovery is in progress.
                return Ok(Status { active: true, ready, display_id: Some(id), kind, error, video, video_url, presented_revision, cue_id, ppt_id });
            }
        }
    }
    Ok(Status { active: true, ready, display_id: Some(id), kind, error, video, video_url, presented_revision, cue_id, ppt_id })
}

#[tauri::command]
pub fn projection_video_control(app: AppHandle, window: WebviewWindow, revision: u64, action: String, value: Option<f64>) -> Result<(), String> {
    require(&window, "main")?;
    let state = lock(&app);
    let p = state.lock().map_err(|_| "Projection state unavailable")?;
    if !p.ready || !p.presented.as_ref().is_some_and(|f| f.revision == revision && f.frame.kind == "video") {
        return Err("Video không còn trình chiếu.".into());
    }
    match action.as_str() {
        "play" | "pause" => (),
        "seek" if value.is_some_and(|v| v.is_finite() && v >= 0.0) => (),
        "volume" if value.is_some_and(|v| v.is_finite() && (0.0..=1.0).contains(&v)) => (),
        _ => return Err("Invalid video control".into()),
    }
    app.emit_to(LABEL, "projection-video-control", VideoControl { revision, action, value }).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn projection_video_report(app: AppHandle, window: WebviewWindow, playback: VideoPlayback) -> Result<(), String> {
    require(&window, LABEL)?;
    if !playback.time.is_finite() || playback.time < 0.0 || !playback.duration.is_finite() || playback.duration < 0.0
        || !playback.volume.is_finite() || !(0.0..=1.0).contains(&playback.volume) { return Err("Invalid video state".into()); }
    let state = lock(&app);
    let mut p = state.lock().map_err(|_| "Projection state unavailable")?;
    if p.presented.as_ref().is_some_and(|f| f.revision == playback.revision && f.frame.kind == "video") {
        if let Some(message) = &playback.error { p.error = Some(message.chars().take(200).collect()); }
        p.video = Some(playback);
    }
    Ok(())
}

#[tauri::command]
pub fn projection_stop(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    require(&window, "main")?;
    clear(&app);
    if let Some(w) = app.get_webview_window(LABEL) { let _ = w.destroy(); }
    crate::dev_sync::release_projection();
    Ok(())
}

pub fn close_output(app: &AppHandle) {
    clear(app);
    if let Some(w) = app.get_webview_window(LABEL) { let _ = w.destroy(); }
    crate::dev_sync::release_projection();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waits_for_transient_window_state() {
        let mut attempts = 0;
        let result = wait_until(|| {
            attempts += 1;
            if attempts < 3 { Err("pending".into()) } else { Ok(()) }
        });
        assert_eq!(attempts, 3);
        assert!(result.is_ok());
    }

    #[test]
    fn validates_local_images_video_tokens_and_test_frames() {
        let valid = Frame { kind: "image".into(), data_url: Some("data:image/png;base64,AAAA".into()), fit: "contain".into(), volume: None, slide: None, ppt_image: None, ppt_native: false, cue_id: None, sink_id: None };
        assert!(valid.validate().is_ok());
        let remote = Frame { data_url: Some("https://example.com/a.png".into()), ..valid.clone() };
        assert!(remote.validate().is_err());
        let svg = Frame { data_url: Some("data:image/svg+xml;base64,AAAA".into()), ..valid.clone() };
        assert!(svg.validate().is_err());
        let test = Frame { kind: "test".into(), data_url: None, fit: "cover".into(), volume: None, slide: None, ppt_image: None, ppt_native: false, cue_id: None, sink_id: None };
        assert!(test.validate().is_ok());
        assert!(Frame { kind:"video".into(), ..test.clone() }.validate().is_err());
        assert!(Frame { kind:"video".into(), data_url: Some("f467b0d2-5b97-4d06-a099-27221b17ee12".into()), ..test }.validate().is_ok());
    }
}





#[tauri::command]
pub fn projection_audio_route(app:AppHandle,window:WebviewWindow,sink_id:String)->Result<(),String>{
 require(&window,"main")?;
 if sink_id.len()>4096{return Err("Invalid audio device".into());}
 app.emit_to(LABEL,"projection-audio-route",sink_id).map_err(|e|e.to_string())
}
