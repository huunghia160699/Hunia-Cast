use tauri::WebviewWindow;
#[tauri::command]
pub async fn audio_sessions(window:WebviewWindow,action:String,id:Option<String>,value:Option<f32>)->Result<serde_json::Value,String>{
    if window.label()!="main"||!matches!(action.as_str(),"list"|"volume"|"mute")||id.as_ref().is_some_and(|s|s.len()>4096)||value.is_some_and(|v|!v.is_finite()||!(0.0..=1.0).contains(&v)){return Err("Invalid audio session request".into());}
    if action!="list"&&(id.is_none()||value.is_none()){return Err("Missing audio session".into());}
    #[cfg(windows)]
    {tauri::async_runtime::spawn_blocking(move||{
        let output=crate::local_source::powershell(include_str!("audio_sessions.ps1"),&[("HUNIA_AUDIO_ACTION",action),("HUNIA_AUDIO_ID",id.unwrap_or_default()),("HUNIA_AUDIO_VALUE",value.unwrap_or_default().to_string())])?;
        serde_json::from_str(&output).map_err(|e|e.to_string())
    }).await.map_err(|e|e.to_string())?}
    #[cfg(not(windows))]
    {Err("Windows Audio Session requires Windows.".into())}
}
