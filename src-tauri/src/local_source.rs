// Only explicitly selected OS files are registered by video.rs.
use serde::{Deserialize,Serialize};
use std::{collections::HashMap,path::PathBuf,sync::Mutex};
use tauri::{AppHandle,Manager,WebviewWindow};
#[derive(Default)]
pub struct AssetStore(pub Mutex<HashMap<String,PathBuf>>);
pub fn remember(app:&AppHandle,id:&str,path:PathBuf)->Result<(),String>{
    app.state::<AssetStore>().0.lock().map_err(|_|"Asset store unavailable")?.insert(id.to_owned(),path);Ok(())
}
pub fn path(app:&AppHandle,id:&str)->Result<PathBuf,String>{
    app.state::<AssetStore>().0.lock().map_err(|_|"Asset store unavailable")?.get(id).cloned().ok_or("Tệp chưa được đăng ký.".into())
}
fn main_only(window:&WebviewWindow)->Result<(),String>{if window.label()=="main"{Ok(())}else{Err("Invalid controller".into())}}
#[derive(Serialize,Deserialize)]
struct Saved { version:u32, data:serde_json::Value, assets:HashMap<String,PathBuf> }
#[derive(Serialize)]
pub struct Restored { data:serde_json::Value, sources:Vec<crate::video::DroppedSource>, failed:usize }
fn scenario_path(app:&AppHandle)->Result<PathBuf,String>{
    let dir=app.path().app_local_data_dir().map_err(|e|e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;Ok(dir.join("scenario.json"))
}
#[tauri::command]
pub fn scenario_save(app:AppHandle,window:WebviewWindow,data:serde_json::Value,ids:Vec<String>)->Result<(),String>{
    main_only(&window)?;
    if ids.len()>500||!ids.iter().all(|id|crate::video::valid_id(id)){return Err("Invalid scenario assets".into());}
    let assets:HashMap<_,_>=ids.into_iter().filter_map(|id|path(&app,&id).ok().map(|p|(id,p))).collect();
    let body=serde_json::to_vec_pretty(&Saved{version:1,data,assets}).map_err(|e|e.to_string())?;
    if body.len()>4*1024*1024{return Err("Kịch bản quá lớn.".into());}
    let dest=scenario_path(&app)?;let tmp=dest.with_extension("tmp");
    std::fs::write(&tmp,body).map_err(|e|e.to_string())?;
    std::fs::rename(tmp,dest).map_err(|e|e.to_string())
}
#[tauri::command]
pub async fn scenario_load(app:AppHandle,window:WebviewWindow)->Result<Option<Restored>,String>{
    main_only(&window)?;
    tauri::async_runtime::spawn_blocking(move||{
        let dest=scenario_path(&app)?;
        if !dest.exists(){return Ok(None);}
        if std::fs::metadata(&dest).map_err(|e|e.to_string())?.len()>4*1024*1024{return Err("Kịch bản quá lớn.".into());}
        let saved:Saved=serde_json::from_slice(&std::fs::read(dest).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        if saved.version!=1||saved.assets.len()>500{return Err("Kịch bản không hợp lệ.".into());}
        let mut sources=Vec::new();let mut failed=0;
        for (id,p) in saved.assets {if crate::video::valid_id(&id){match crate::video::import_path(&app,id,p){Ok(s)=>sources.push(s),Err(_)=>failed+=1}}else{failed+=1}}
        Ok(Some(Restored{data:saved.data,sources,failed}))
    }).await.map_err(|e|e.to_string())?
}
#[cfg(windows)]
pub fn powershell(script:&str,envs:&[(&str,String)])->Result<String,String>{
    use base64::Engine;
    use std::{process::Command,os::windows::process::CommandExt};
    let bytes:Vec<u8>=script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let encoded=base64::engine::general_purpose::STANDARD.encode(bytes);
    let root=std::env::var_os("SystemRoot").ok_or("Windows directory unavailable")?;
    let exe=PathBuf::from(root).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let result=Command::new(exe).args(["-NoLogo","-NoProfile","-NonInteractive","-STA","-EncodedCommand",&encoded]).envs(envs.iter().map(|(k,v)|(*k,v))).creation_flags(0x08000000).output().map_err(|e|e.to_string())?;
    if !result.status.success(){return Err(String::from_utf8_lossy(&result.stderr).trim().to_owned());}
    Ok(String::from_utf8_lossy(&result.stdout).trim().to_owned())
}
#[derive(Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct PdfPage{count:u32,url:Option<String>}
#[tauri::command]
pub async fn pdf_page(app:AppHandle,window:WebviewWindow,id:String,page:u32)->Result<PdfPage,String>{
    main_only(&window)?;
    let file=path(&app,&id)?;
    if !file.extension().is_some_and(|e|e.eq_ignore_ascii_case("pdf")){return Err("Không phải PDF.".into());}
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move||{
            let json=powershell(include_str!("pdf.ps1"),&[("HUNIA_PDF",file.to_string_lossy().into_owned()),("HUNIA_PAGE",page.to_string())])?;
            serde_json::from_str(&json).map_err(|e|e.to_string())
        }).await.map_err(|e|e.to_string())?
    }
    #[cfg(not(windows))]
    {let _=page;Err("PDF requires Windows.".into())}
}
#[tauri::command]
pub async fn shortcut_launch(app:AppHandle,window:WebviewWindow,id:String)->Result<String,String>{
    main_only(&window)?;
    let file=path(&app,&id)?;
    if !file.extension().is_some_and(|e|e.eq_ignore_ascii_case("lnk")||e.eq_ignore_ascii_case("url")){return Err("Không phải shortcut.".into());}
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move||powershell(r#"$ErrorActionPreference='Stop'; $p=$env:HUNIA_SHORTCUT; $name=''; if($p.EndsWith('.lnk',[StringComparison]::OrdinalIgnoreCase)){ $s=(New-Object -ComObject WScript.Shell).CreateShortcut($p); $name=[IO.Path]::GetFileNameWithoutExtension($s.TargetPath) }; Start-Process -FilePath $p; [Console]::WriteLine($name)"#,&[("HUNIA_SHORTCUT",file.to_string_lossy().into_owned())])).await.map_err(|e|e.to_string())?
    }
    #[cfg(not(windows))]
    {Err("Shortcut requires Windows.".into())}
}
fn safe_web(url:&str)->Result<url::Url,String>{
    let u=url::Url::parse(url).map_err(|_|"URL không hợp lệ")?;
    if !matches!(u.scheme(),"http"|"https")||!u.username().is_empty()||u.password().is_some()||u.host_str().is_none(){return Err("Chỉ mở HTTP/HTTPS, không chứa thông tin đăng nhập.".into());}
    let host=u.host_str().unwrap_or_default().trim_end_matches('.').to_ascii_lowercase();
    if matches!(u.host(),Some(url::Host::Ipv4(ip)) if ip.is_loopback()||ip.is_unspecified()) || matches!(u.host(),Some(url::Host::Ipv6(ip)) if ip.is_loopback()||ip.is_unspecified()||ip.to_ipv4_mapped().is_some_and(|v|v.is_loopback()||v.is_unspecified())) || host=="localhost"||host.ends_with(".localhost")||host=="tauri.localhost"||host=="ipc.localhost"||host.starts_with("127.")||host=="[::1]"||host=="0.0.0.0"{return Err("Không mở nguồn nội bộ của ứng dụng.".into());}
    Ok(u)
}
#[tauri::command]
pub async fn website_open(app:AppHandle,window:WebviewWindow,id:String,url:String,token:String)->Result<(),String>{
    main_only(&window)?;
    if !crate::video::valid_id(&id)||!crate::video::valid_id(&token){return Err("Invalid website ID".into());}
    let url=safe_web(&url)?;
    #[cfg(windows)]
    {
        use tauri::{WebviewWindowBuilder,WebviewUrl,PhysicalPosition,PhysicalSize};
        let label=format!("website-{id}");
        let source=if let Some(w)=app.get_webview_window(&label){w}else{
            let w=WebviewWindowBuilder::new(&app,&label,WebviewUrl::External(url))
                .title("Hunia Cast · Website").visible(false).focused(false).inner_size(1000.,650.).on_navigation(|u|safe_web(u.as_str()).is_ok()).build().map_err(|e|e.to_string())?;
            let m=app.primary_monitor().map_err(|e|e.to_string())?.ok_or("Không xác định màn hình chính")?;
            let p=m.position();let s=m.size();
            w.set_size(PhysicalSize::new(s.width.min(1000),s.height.min(650))).map_err(|e|e.to_string())?;
            w.set_position(PhysicalPosition::new(p.x+20,p.y+20)).map_err(|e|e.to_string())?;
            w
        };
        source.show().map_err(|e|e.to_string())?;
        crate::website_dock::lower(&source);
        crate::capture::start_website(app,token,source).await
    }
    #[cfg(not(windows))]
    {let _=(app,url,token);Err("Website requires Windows.".into())}
}
