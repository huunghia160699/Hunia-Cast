//! Pilot: a dedicated borderless output window for a still image or test pattern.
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const LABEL: &str = "projection";
const MAX_IMAGE_URL: usize = 24 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    kind: String,
    data_url: Option<String>,
    fit: String,
}
impl Frame {
    fn validate(&self) -> Result<(), String> {
        if !matches!(self.fit.as_str(), "contain" | "cover") { return Err("Invalid fit mode".into()); }
        match self.kind.as_str() {
            "test" | "black" if self.data_url.is_none() => Ok(()),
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
pub struct Status { active: bool, ready: bool, display_id: Option<String>, kind: Option<String> }
#[derive(Default)]
pub struct Projection { revision: u64, display: Option<String>, frame: Option<Frame>, ready: bool }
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
    if let Ok(mut state) = lock(app).lock() {
        state.revision = state.revision.wrapping_add(1);
        state.display = None; state.frame = None; state.ready = false;
    }
    if let Some(w) = app.get_webview_window(LABEL) { let _ = w.hide(); }
}
fn output_on_target(app: &AppHandle, window: &WebviewWindow, id: &str) -> Result<(), String> {
    let (pos, size) = monitor_bounds(app, id)?;
    let actual = window.outer_position().map_err(|e| e.to_string())?;
    let actual_size = window.outer_size().map_err(|e| e.to_string())?;
    // Allow one pixel rounding on a fractional-DPI display, never an entirely different monitor.
    if (actual.x as i64 - pos.x as i64).abs() > 1 || (actual.y as i64 - pos.y as i64).abs() > 1
        || (actual_size.width as i64 - size.width as i64).abs() > 1 || (actual_size.height as i64 - size.height as i64).abs() > 1 {
        return Err("Không đặt được cửa sổ đúng kích thước máy chiếu.".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn projection_start(app: AppHandle, window: WebviewWindow, display_id: String, frame: Frame) -> Result<(), String> {
    require(&window, "main")?;
    if !cfg!(windows) { return Err("Pilot projection requires Windows.".into()); }
    frame.validate()?;
    let (pos, size) = monitor_bounds(&app, &display_id)?;
    // Clear the previous state before repositioning. The status poll must not
    // invalidate a new session while the window is still being created.
    clear(&app);
    let result = (|| -> Result<(), String> {
        let out = if let Some(w) = app.get_webview_window(LABEL) { w } else {
            WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html".into()))
                .title("Hunia Cast Output").visible(false).decorations(false)
                .resizable(false).skip_taskbar(true).always_on_top(true).focused(false)
                .build().map_err(|e| e.to_string())?
        };
        out.set_position(pos).map_err(|e| e.to_string())?;
        out.set_size(size).map_err(|e| e.to_string())?;
        out.set_position(pos).map_err(|e| e.to_string())?;
        output_on_target(&app, &out, &display_id)?;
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
    if result.is_err() { clear(&app); }
    result
}

#[tauri::command]
pub fn projection_frame(app: AppHandle, window: WebviewWindow) -> Result<Option<OutputFrame>, String> {
    require(&window, LABEL)?;
    let state = lock(&app); let p = state.lock().map_err(|_| "Projection state unavailable")?;
    Ok(p.frame.clone().map(|frame| OutputFrame { revision: p.revision, frame }))
}

#[tauri::command]
pub async fn projection_ready(app: AppHandle, window: WebviewWindow, revision: u64) -> Result<(), String> {
    require(&window, LABEL)?;
    let state = lock(&app);
    let mut p = state.lock().map_err(|_| "Projection state unavailable")?;
    if p.revision != revision || p.ready { return Ok(()); }
    let Some(id) = p.display.as_ref() else { return Ok(()); };
    output_on_target(&app, &window, id)?;
    window.show().map_err(|e| e.to_string())?;
    p.ready = true;
    Ok(())
}

#[tauri::command]
pub fn projection_status(app: AppHandle, window: WebviewWindow) -> Result<Status, String> {
    require(&window, "main")?;
    let (display, ready, kind) = {
        let state = lock(&app); let p = state.lock().map_err(|_| "Projection state unavailable")?;
        (p.display.clone(), p.ready, p.frame.as_ref().map(|f| f.kind.clone()))
    };
    let Some(id) = display else { return Ok(Status::default()); };
    let valid = app.get_webview_window(LABEL).is_some_and(|w| monitor_bounds(&app, &id).is_ok() && (!ready || output_on_target(&app, &w, &id).is_ok()));
    if !valid { clear(&app); return Ok(Status::default()); }
    Ok(Status { active: true, ready, display_id: Some(id), kind })
}

#[tauri::command]
pub fn projection_stop(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    require(&window, "main")?;
    clear(&app);
    Ok(())
}

pub fn close_output(app: &AppHandle) {
    clear(app);
    if let Some(w) = app.get_webview_window(LABEL) { let _ = w.destroy(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_only_local_images_or_test_frames() {
        let valid = Frame { kind: "image".into(), data_url: Some("data:image/png;base64,AAAA".into()), fit: "contain".into() };
        assert!(valid.validate().is_ok());
        let remote = Frame { data_url: Some("https://example.com/a.png".into()), ..valid.clone() };
        assert!(remote.validate().is_err());
        let svg = Frame { data_url: Some("data:image/svg+xml;base64,AAAA".into()), ..valid.clone() };
        assert!(svg.validate().is_err());
        let test = Frame { kind: "test".into(), data_url: None, fit: "cover".into() };
        assert!(test.validate().is_ok());
        assert!(Frame { kind:"video".into(), ..test }.validate().is_err());
    }
}
