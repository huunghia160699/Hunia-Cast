use serde::Serialize;
use tauri::AppHandle;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Display {
    id: String,
    name: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale_factor: f64,
    primary: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppWindow {
    id: String,
    title: String,
    app_name: String,
    pid: u32,
    minimized: bool,
}

#[tauri::command]
pub fn list_displays(app: AppHandle) -> Result<Vec<Display>, String> {
    let primary = app.primary_monitor().map_err(|e| e.to_string())?;
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let mut displays: Vec<_> = monitors
        .into_iter()
        .enumerate()
        .map(|(index, m)| {
            let p = m.position();
            let s = m.size();
            let name = m.name().cloned().unwrap_or_else(|| format!("Display {}", index + 1));
            let is_primary = primary.as_ref().is_some_and(|a| a.position() == p && a.size() == s);
            Display {
                id: format!("{}:{}:{}:{}", p.x, p.y, s.width, s.height),
                name,
                x: p.x,
                y: p.y,
                width: s.width,
                height: s.height,
                scale_factor: m.scale_factor(),
                primary: is_primary,
            }
        })
        .collect();
    displays.sort_by_key(|d| (!d.primary, d.x, d.y));
    Ok(displays)
}

#[tauri::command]
pub async fn list_windows(app: AppHandle) -> Result<Vec<AppWindow>, String> {
    let result = tauri::async_runtime::spawn_blocking(platform::windows)
        .await
        .map_err(|e| e.to_string())?;
    if let Err(ref e) = result {
        let _ = crate::preferences::append_log(&app, "inventory", e);
    }
    result
}

#[tauri::command]
pub async fn window_icon(id: String, pid: u32) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || platform::icon(&id, pid))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(windows)]
pub fn is_listed_window(hwnd: usize, pid: u32) -> bool {
    platform::is_listed_window(hwnd, pid)
}
#[cfg(windows)]
pub fn is_powerpoint_process(pid: u32) -> bool { platform::is_powerpoint_process(pid) }

#[cfg(not(windows))]
mod platform {
    use super::*;
    pub fn windows() -> Result<Vec<AppWindow>, String> {
        Err("Window inventory is supported only on Windows".into())
    }
    pub fn icon(_: &str, _: u32) -> Result<Option<String>, String> {
        Ok(None)
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use base64::Engine;
    use std::{mem::{size_of, zeroed}, path::Path, ptr::null_mut};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, BOOL, HWND, LPARAM},
        Graphics::{
            Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
            Gdi::{CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO, BI_RGB, DIB_RGB_COLORS},
        },
        System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
        UI::{
            Shell::{ExtractIconExW},
            WindowsAndMessaging::{
                DestroyIcon, DrawIconEx, EnumWindows, GetWindow, GetWindowLongPtrW,
                GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
                IsIconic, IsWindow, IsWindowVisible, DI_NORMAL, GW_OWNER, GWL_EXSTYLE,
                WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
            },
        },
    };

    fn process_path(pid: u32) -> Option<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() { return None; }
            let mut buffer = vec![0u16; 32768];
            let mut len = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut len);
            CloseHandle(handle);
            (ok != 0).then(|| String::from_utf16_lossy(&buffer[..len as usize]))
        }
    }

    pub fn is_powerpoint_process(pid: u32) -> bool {
        process_path(pid).and_then(|path| Path::new(&path).file_name().map(|s| s.to_string_lossy().into_owned()))
            .is_some_and(|s| s.eq_ignore_ascii_case("POWERPNT.EXE"))
    }

    fn get_pid(hwnd: HWND) -> u32 {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid); }
        pid
    }

    pub fn is_listed_window(hwnd: usize, pid: u32) -> bool {
        let hwnd = hwnd as HWND;
        (unsafe { IsWindow(hwnd) != 0 }) && get_pid(hwnd) == pid && inspect(hwnd).is_some()
    }

    fn inspect(hwnd: HWND) -> Option<AppWindow> {
        unsafe {
            if IsWindowVisible(hwnd) == 0 { return None; }
            let pid = get_pid(hwnd);
            if pid == 0 || pid == std::process::id() { return None; }
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if style & WS_EX_TOOLWINDOW != 0 { return None; }
            if !GetWindow(hwnd, GW_OWNER).is_null() && style & WS_EX_APPWINDOW == 0 { return None; }
            let mut cloaked: u32 = 0;
            if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), size_of::<u32>() as u32) >= 0 && cloaked != 0 {
                return None;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 { return None; }
            let mut title = vec![0u16; (len as usize).min(32767) + 1];
            let read = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
            if read <= 0 { return None; }
            let title = String::from_utf16_lossy(&title[..read as usize]).trim().to_string();
            if title.is_empty() { return None; }
            let app_name = process_path(pid)
                .and_then(|path| Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned()))
                .unwrap_or_else(|| format!("PID {}", pid));
            Some(AppWindow { id: format!("{:x}", hwnd as usize), title, app_name, pid, minimized: IsIconic(hwnd) != 0 })
        }
    }

    unsafe extern "system" fn callback(hwnd: HWND, context: LPARAM) -> BOOL {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Some(window) = inspect(hwnd) {
                (&mut *(context as *mut Vec<AppWindow>)).push(window);
            }
        }));
        if result.is_ok() { 1 } else { 0 }
    }

    pub fn windows() -> Result<Vec<AppWindow>, String> {
        let mut list = Vec::new();
        let ok = unsafe { EnumWindows(Some(callback), (&mut list as *mut Vec<AppWindow>) as LPARAM) };
        if ok == 0 { return Err("Could not finish enumerating windows".into()); }
        Ok(list)
    }

    pub fn icon(id: &str, pid: u32) -> Result<Option<String>, String> {
        let hwnd = usize::from_str_radix(id, 16).map_err(|_| "Invalid window ID")? as HWND;
        if unsafe { IsWindow(hwnd) } == 0 || get_pid(hwnd) != pid || inspect(hwnd).is_none() {
            return Ok(None);
        }
        let Some(path) = process_path(pid) else { return Ok(None); };
        let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let mut hicon = null_mut();
            let count = ExtractIconExW(wide.as_ptr(), 0, &mut hicon, null_mut(), 1);
            if count == 0 || hicon.is_null() { return Ok(None); }
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() { DestroyIcon(hicon); return Ok(None); }
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = 32;
            info.bmiHeader.biHeight = -32;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                if !bitmap.is_null() { DeleteObject(bitmap); }
                DeleteDC(dc);
                DestroyIcon(hicon);
                return Ok(None);
            }
            let old = SelectObject(dc, bitmap);
            if old.is_null() || old as isize == -1 {
                DeleteObject(bitmap); DeleteDC(dc); DestroyIcon(hicon); return Ok(None);
            }
            let pixels = std::slice::from_raw_parts_mut(bits.cast::<u8>(), 32 * 32 * 4);
            // Opaque dark backing supports both classic masked and alpha-blended icons.
            for p in pixels.chunks_exact_mut(4) { p.copy_from_slice(&[42, 35, 29, 255]); }
            let drawn = DrawIconEx(dc, 0, 0, hicon, 32, 32, 0, null_mut(), DI_NORMAL);
            let mut rgba = Vec::with_capacity(pixels.len());
            for p in pixels.chunks_exact(4) { rgba.extend_from_slice(&[p[2], p[1], p[0], 255]); }
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            DestroyIcon(hicon);
            if drawn == 0 { return Ok(None); }
            let mut bytes = Vec::new();
            {
                let mut encoder = png::Encoder::new(&mut bytes, 32, 32);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                encoder.write_header().map_err(|e| e.to_string())?
                    .write_image_data(&rgba).map_err(|e| e.to_string())?;
            }
            Ok(Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))))
        }
    }
}

