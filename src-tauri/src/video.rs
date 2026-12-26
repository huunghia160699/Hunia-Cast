// Serve only explicitly selected local video files, via a loopback-only,
// per-session HTTP server with byte-range support. No file path comes from HTTP.
use serde::Serialize;
use std::{
    collections::HashMap, fs::File, io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpListener, TcpStream}, path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}},
    thread, time::Duration,
};
use tauri::{AppHandle, Manager, Emitter, WebviewWindow};
use base64::Engine;

#[derive(Clone)]
struct Source { path: PathBuf, mime: &'static str }
#[derive(Default)]
struct Registry { sources: HashMap<String, Source>, port: Option<u16>, dropped: HashMap<String, PathBuf> }
#[derive(Clone, Default)]
pub struct VideoStore(Arc<Mutex<Registry>>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSource { id: String, name: String, url: String }
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DroppedSource { pub(crate) id: String, pub(crate) name: String, pub(crate) url: String, pub(crate) kind: &'static str }

pub fn valid_id(id: &str) -> bool {
    id.len() == 36 && id.bytes().enumerate().all(|(i,c)| if [8,13,18,23].contains(&i) { c == b'-' } else { c.is_ascii_hexdigit() })
}
fn mime(path: &std::path::Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "mp4" | "m4v" => Some("video/mp4"), "webm" => Some("video/webm"),
        "mov" => Some("video/quicktime"), "mkv" => Some("video/x-matroska"), _ => None,
    }
}
fn url(port: u16, id: &str) -> String { format!("http://127.0.0.1:{port}/{id}") }
pub fn source_url(app: &AppHandle, id: &str) -> Result<String, String> {
    let store = app.state::<VideoStore>();
    let data = store.inner().0.lock().map_err(|_| "Video store unavailable")?;
    let port = data.port.ok_or("Chưa chọn video.")?;
    if !data.sources.contains_key(id) { return Err("Video không tồn tại trong phiên làm việc.".into()); }
    Ok(url(port, id))
}

#[cfg(windows)]
pub fn pick_path(owner: usize, powerpoint: bool) -> Result<Option<PathBuf>, String> {
    let filter = if powerpoint { "PowerPoint (*.ppt;*.pptx;*.pps;*.ppsx)\0*.ppt;*.pptx;*.pps;*.ppsx\0\0" } else { "Video (*.mp4;*.webm;*.mov;*.mkv;*.m4v)\0*.mp4;*.webm;*.mov;*.mkv;*.m4v\0\0" };
    Ok(pick_paths(owner,filter,false)?.into_iter().next())
}
#[cfg(windows)]
fn pick_paths(owner:usize,filter_text:&str,multiple:bool)->Result<Vec<PathBuf>,String>{
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, CommDlgExtendedError, OPENFILENAMEW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OFN_NOCHANGEDIR, OFN_EXPLORER, OFN_ALLOWMULTISELECT, OFN_NODEREFERENCELINKS};
    let filter: Vec<u16> = filter_text.encode_utf16().collect();
    let mut buffer = vec![0u16; 32768];
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = owner as _;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.nFilterIndex = 1;
    dialog.lpstrFile = buffer.as_mut_ptr();
    dialog.nMaxFile = buffer.len() as u32;
    dialog.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
    if multiple { dialog.Flags |= OFN_ALLOWMULTISELECT | OFN_NODEREFERENCELINKS; }
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 { Ok(Vec::new()) } else { Err(format!("Không mở được hộp chọn tệp ({error}).")) };
    }
    let parts:Vec<OsString> = buffer.split(|x|*x==0).take_while(|p|!p.is_empty()).map(OsString::from_wide).collect();
    if parts.len() <= 1 { return Ok(parts.into_iter().map(PathBuf::from).collect()); }
    let dir=PathBuf::from(parts[0].as_os_str());
    Ok(parts.iter().skip(1).map(|name|dir.join(name.as_os_str())).collect())
}

#[derive(Serialize)]
pub struct PickedMedia { sources:Vec<DroppedSource>, failed:usize }
#[tauri::command]
pub async fn media_pick(app:AppHandle,window:WebviewWindow,ids:Vec<String>)->Result<PickedMedia,String>{
    if window.label()!="main" || ids.is_empty() || ids.len()>100 || !ids.iter().all(|id|valid_id(id)) { return Err("Invalid media picker request".into()); }
    #[cfg(windows)]
    {
        let owner=window.hwnd().map_err(|e|e.to_string())?.0 as usize;
        let paths=tauri::async_runtime::spawn_blocking(move||pick_paths(owner,"Tệp trình chiếu\0*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp;*.mp4;*.webm;*.mov;*.mkv;*.m4v;*.ppt;*.pptx;*.pps;*.ppsx;*.pdf;*.lnk;*.url;*.mp3;*.wav;*.ogg;*.opus;*.m4a;*.aac;*.flac;*.wma\0\0",true)).await.map_err(|e|e.to_string())??;
        tauri::async_runtime::spawn_blocking(move||{
            let mut result=PickedMedia{sources:Vec::new(),failed:paths.len().saturating_sub(ids.len())};
            for (path,id) in paths.into_iter().zip(ids) {
                match import_path(&app,id,path) { Ok(source)=>result.sources.push(source), Err(_)=>result.failed+=1 }
            }
            Ok::<PickedMedia,String>(result)
        }).await.map_err(|e|e.to_string())?
    }
    #[cfg(not(windows))]
    { let _=app; Err("Media picker requires Windows.".into()) }
}

#[tauri::command]
pub async fn video_pick(app: AppHandle, window: WebviewWindow, id: String) -> Result<Option<VideoSource>, String> {
    if window.label() != "main" || !valid_id(&id) { return Err("Invalid video source request".into()); }
    #[cfg(not(windows))]
    { let _ = app; return Err("Video picker requires Windows.".into()); }
    #[cfg(windows)]
    {
        let owner = window.hwnd().map_err(|e| e.to_string())?.0 as usize;
        let selected = tauri::async_runtime::spawn_blocking(move || pick_path(owner, false)).await.map_err(|e| e.to_string())??;
        let Some(path) = selected else { return Ok(None); };
        if mime(&path).is_none(){return Err("Định dạng video không được hỗ trợ.".into());}
        tauri::async_runtime::spawn_blocking(move||import_path(&app,id,path).map(|s|Some(VideoSource{id:s.id,name:s.name,url:s.url}))).await.map_err(|e|e.to_string())?
    }
}

fn register_video(app: &AppHandle, id: String, path: PathBuf) -> Result<VideoSource, String> {
    register_stream(app,id,path,None)
}
fn register_stream(app:&AppHandle,id:String,path:PathBuf, audio:Option<&'static str>)->Result<VideoSource,String>{
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        let mime = audio.or_else(||mime(&path)).ok_or("Định dạng video không được hỗ trợ.")?;
        let file = File::open(&path).map_err(|e| e.to_string())?;
        if !file.metadata().map_err(|e| e.to_string())?.is_file() { return Err("Chọn tệp video.".into()); }
        let name = path.file_name().ok_or("Invalid video filename")?.to_string_lossy().into_owned();
        let store = app.state::<VideoStore>();
        let mut data = store.inner().0.lock().map_err(|_| "Video store unavailable")?;
        let port = match data.port {
            Some(p) => p,
            None => {
                let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
                let p = listener.local_addr().map_err(|e| e.to_string())?.port();
                let registry = Arc::clone(&store.inner().0);
                thread::spawn(move || serve(listener, registry));
                data.port = Some(p);
                p
            }
        };
        data.sources.insert(id.clone(), Source { path, mime });
        Ok(VideoSource { url: url(port, &id), id, name })
}
fn image_mime(path: &std::path::Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"), "jpg" | "jpeg" => Some("image/jpeg"), "webp" => Some("image/webp"),
        "gif" => Some("image/gif"), "bmp" => Some("image/bmp"), _ => None,
    }
}
// Only paths delivered by Tauri's native drop event may be imported by this
// command. The renderer cannot register an arbitrary filesystem path.
pub fn record_drop(app: &AppHandle, paths: &[PathBuf]) {
    let store = app.state::<VideoStore>();
    let keys = if let Ok(mut data) = store.inner().0.lock() {
        if data.dropped.len() > 256 { data.dropped.clear(); }
        paths.iter().take(100).map(|path| {
            let key = path.to_string_lossy().into_owned();
            data.dropped.insert(key.clone(), path.clone());
            key
        }).collect::<Vec<_>>()
    } else { return; };
    let _ = app.emit_to("main", "media-dropped", keys);
}
#[tauri::command]
pub async fn media_import_dropped(app: AppHandle, window: WebviewWindow, id: String, path: String) -> Result<DroppedSource, String> {
    if window.label() != "main" || !valid_id(&id) { return Err("Invalid drop request".into()); }
    let path = {
        let store = app.state::<VideoStore>();
        let mut data = store.inner().0.lock().map_err(|_| "Media store unavailable")?;
        data.dropped.remove(&path).ok_or("Tệp chưa được kéo thả vào ứng dụng.")?
    };
    tauri::async_runtime::spawn_blocking(move||import_path(&app,id,path)).await.map_err(|e|e.to_string())?
}
pub fn import_path(app:&AppHandle,id:String,path:PathBuf)->Result<DroppedSource,String>{
    if !valid_id(&id) {return Err("Invalid asset ID".into());}
    let supported=audio_mime(&path).is_some()||mime(&path).is_some()||image_mime(&path).is_some()||
        crate::powerpoint::is_ppt(&path)||path.extension().is_some_and(|e|["pdf","lnk","url"].iter().any(|kind|e.eq_ignore_ascii_case(*kind)));
    if !supported {return Err("Định dạng tệp không được hỗ trợ.".into());}
    if image_mime(&path).is_some()&&std::fs::metadata(&path).is_ok_and(|m|m.len()>16*1024*1024){return Err("Ảnh phải nhỏ hơn 16 MB.".into());}
    let managed=crate::local_source::store_asset(app,&id,&path)?;
    let result=import_asset(app,id.clone(),managed.clone())?;
    crate::local_source::remember(app,&id,managed)?;
    Ok(result)
}
fn audio_mime(path:&std::path::Path)->Option<&'static str>{
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str(){
        "mp3"=>Some("audio/mpeg"),"wav"=>Some("audio/wav"),"ogg"|"opus"=>Some("audio/ogg"),"m4a"|"aac"=>Some("audio/mp4"),"flac"=>Some("audio/flac"),"wma"=>Some("audio/x-ms-wma"),_=>None
    }
}
#[tauri::command]
pub async fn audio_pick(app:AppHandle,window:WebviewWindow,id:String)->Result<Option<DroppedSource>,String>{
    if window.label()!="main"||!valid_id(&id){return Err("Invalid audio picker".into());}
    #[cfg(windows)]
    {
        let owner=window.hwnd().map_err(|e|e.to_string())?.0 as usize;
        let file=tauri::async_runtime::spawn_blocking(move||pick_paths(owner,"Âm thanh\0*.mp3;*.wav;*.ogg;*.opus;*.m4a;*.aac;*.flac;*.wma\0\0",false)).await.map_err(|e|e.to_string())??;
        match file.into_iter().next(){Some(p)=>{if audio_mime(&p).is_none(){return Err("Không phải âm thanh.".into());}tauri::async_runtime::spawn_blocking(move||import_path(&app,id,p).map(Some)).await.map_err(|e|e.to_string())?},None=>Ok(None)}
    }
    #[cfg(not(windows))]
    {let _=app;Err("Windows only".into())}
}
fn import_asset(app:&AppHandle,id:String,path:PathBuf)->Result<DroppedSource,String>{
    if let Some(mime)=audio_mime(&path){
        let s=register_stream(app,id,path,Some(mime))?;return Ok(DroppedSource{id:s.id,name:s.name,url:s.url,kind:"audio"});
    }
    if let Some(kind)=path.extension().and_then(|e|e.to_str()).and_then(|e|match e.to_ascii_lowercase().as_str(){"pdf"=>Some("pdf"),"lnk"|"url"=>Some("shortcut"),_=>None}){
        return Ok(DroppedSource{id,name:path.file_name().unwrap_or_default().to_string_lossy().into_owned(),url:String::new(),kind});
    }
    if crate::powerpoint::is_ppt(&path) {
        let ppt = crate::powerpoint::register(app, id, path)?;
        return Ok(DroppedSource { id: ppt.id, name: ppt.name, url: ppt.url, kind: "ppt" });
    }
    if mime(&path).is_some() {
        let video = register_video(app, id, path)?;
        return Ok(DroppedSource { id: video.id, name: video.name, url: video.url, kind: "video" });
    }
    let mime = image_mime(&path).ok_or("Chỉ hỗ trợ ảnh, video hoặc PowerPoint.")?;
    let mut data = Vec::new();
    File::open(&path).map_err(|e| e.to_string())?.take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.is_empty() || data.len() > 16 * 1024 * 1024 { return Err("Ảnh phải nhỏ hơn 16 MB.".into()); }
    let name = path.file_name().ok_or("Invalid filename")?.to_string_lossy().into_owned();
    let url = format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(data));
    Ok(DroppedSource { id, name, url, kind: "image" })
}

fn serve(listener: TcpListener, registry: Arc<Mutex<Registry>>) {
    let workers = Arc::new(AtomicUsize::new(0));
    for conn in listener.incoming() {
        let Ok(stream) = conn else { continue; };
        if workers.fetch_add(1, Ordering::AcqRel) >= 16 {
            workers.fetch_sub(1, Ordering::AcqRel);
            drop(stream); continue;
        }
        let data = Arc::clone(&registry);
        let count = Arc::clone(&workers);
        thread::spawn(move || { let _ = respond(stream, &data); count.fetch_sub(1, Ordering::AcqRel); });
    }
}

fn range(value: Option<&str>, length: u64) -> Option<(u64, u64, bool)> {
    if length == 0 { return None; }
    let Some(value) = value else { return Some((0, length - 1, false)); };
    let (a,b) = value.strip_prefix("bytes=")?.split_once('-')?;
    if a.is_empty() {
        let suffix = b.parse::<u64>().ok()?;
        if suffix == 0 { return None; }
        return Some((length.saturating_sub(suffix), length - 1, true));
    }
    let start = a.parse::<u64>().ok()?;
    let end = if b.is_empty() { length - 1 } else { b.parse::<u64>().ok()?.min(length - 1) };
    if start >= length || start > end { None } else { Some((start, end, true)) }
}

fn empty(out: &mut TcpStream, status: &str) -> io::Result<()> {
    write!(out, "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
}
fn respond(mut stream: TcpStream, registry: &Mutex<Registry>) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(15)))?;
    let (method, id, requested) = {
        let mut input = BufReader::new((&stream).take(16 * 1024));
        let mut line = String::new();
        input.read_line(&mut line)?;
        let parts: Vec<_> = line.split_whitespace().collect();
        if parts.len() != 3 || !matches!(parts[0], "GET" | "HEAD") { return Ok(()); }
        let method = parts[0].to_owned();
        let id = parts[1].trim_start_matches('/').to_owned();
        let mut requested = None;
        loop {
            line.clear();
            if input.read_line(&mut line)? == 0 { return Ok(()); }
            if line == "\r\n" || line == "\n" { break; }
            if let Some((k,v)) = line.split_once(':') {
                if k.eq_ignore_ascii_case("range") { requested = Some(v.trim().to_owned()); }
            }
        }
        (method, id, requested)
    };
    let source = registry.lock().ok().and_then(|d| d.sources.get(&id).cloned());
    let Some(source) = source else { return empty(&mut stream, "404 Not Found"); };
    let Ok(mut file) = File::open(&source.path) else { return empty(&mut stream, "404 Not Found"); };
    let length = file.metadata()?.len();
    let Some((start,end,partial)) = range(requested.as_deref(), length) else {
        return write!(stream, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{length}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    };
    let size = end - start + 1;
    let status = if partial { "206 Partial Content" } else { "200 OK" };
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {}\r\nContent-Length: {size}\r\nAccept-Ranges: bytes\r\nCache-Control: no-store\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\n", source.mime)?;
    if partial { write!(stream, "Content-Range: bytes {start}-{end}/{length}\r\n")?; }
    write!(stream, "\r\n")?;
    if method == "GET" {
        file.seek(SeekFrom::Start(start))?;
        io::copy(&mut file.take(size), &mut stream)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn serves_only_registered_file_and_requested_range() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let file_path = std::env::temp_dir().join(format!("hunia-range-test-{}-{stamp}", std::process::id()));
        std::fs::write(&file_path, b"0123456789").unwrap();
        let id = "f467b0d2-5b97-4d06-a099-27221b17ee12";
        let mut map = Registry::default();
        map.sources.insert(id.into(), Source { path: file_path.clone(), mime: "video/mp4" });
        let registry = Arc::new(Mutex::new(map));
        let listener = TcpListener::bind(("127.0.0.1",0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let worker = thread::spawn(move || {
            for _ in 0..2 { respond(listener.accept().unwrap().0, &registry).unwrap(); }
        });
        let fetch = |path: &str| {
            let mut client = TcpStream::connect(addr).unwrap();
            client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            write!(client, "GET /{path} HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes=2-5\r\n\r\n").unwrap();
            let mut result = String::new();
            client.read_to_string(&mut result).unwrap();
            result
        };
        let response = fetch(id);
        assert!(response.starts_with("HTTP/1.1 206"));
        assert!(response.ends_with("2345"));
        assert!(fetch("unregistered").starts_with("HTTP/1.1 404"));
        worker.join().unwrap();
        std::fs::remove_file(file_path).unwrap();
    }

    #[test]
    fn ranges_and_tokens() {
        assert_eq!(range(Some("bytes=10-"),100),Some((10,99,true)));
        assert_eq!(range(Some("bytes=-8"),100),Some((92,99,true)));
        assert_eq!(range(Some("bytes=20-40"),100),Some((20,40,true)));
        assert_eq!(range(Some("bytes=100-"),100),None);
        assert_eq!(range(Some("bytes=0-1,3-4"),100),None);
        assert_eq!(range(None,100),Some((0,99,false)));
        assert!(valid_id("f467b0d2-5b97-4d06-a099-27221b17ee12"));
        assert!(!valid_id("../private.mp4"));
    }
}

