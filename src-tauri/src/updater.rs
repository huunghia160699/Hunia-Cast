use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;
use url::Url;
const BASE: &str = match option_env!("HUNIA_CAST_UPDATE_BASE_URL") { Some(v) => v, None => "" };
const KEY: &str = match option_env!("HUNIA_CAST_UPDATE_PUBLIC_KEY") { Some(v) => v, None => "" };

fn endpoint(base: &str) -> Result<Url, String> {
    let url = Url::parse(base).map_err(|_| "Update URL is not configured")?;
    let host = url.host_str().unwrap_or_default();
    if url.scheme() != "https" || !host.ends_with(".public.blob.vercel-storage.com")
        || url.path() != "/" || url.query().is_some() || url.fragment().is_some()
        || !url.username().is_empty() || url.password().is_some() || url.port().is_some() {
        return Err("Expected HTTPS Vercel Blob public origin".into());
    }
    url.join("hunia-cast/alpha/latest.json").map_err(|e| e.to_string())
}
fn configured() -> bool { !cfg!(debug_assertions) && !KEY.trim().is_empty() && endpoint(BASE).is_ok() }
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateConfig { configured: bool, development: bool, channel: &'static str, version: &'static str }
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo { available: bool, version: Option<String>, notes: Option<String> }

#[tauri::command]
pub fn update_configuration() -> UpdateConfig {
    UpdateConfig { configured: configured(), development: cfg!(debug_assertions), channel: "alpha", version: env!("CARGO_PKG_VERSION") }
}
fn updater(app: &AppHandle) -> Result<tauri_plugin_updater::Updater, String> {
    if !configured() { return Err("Update channel has not been configured for this build".into()); }
    app.updater_builder().pubkey(KEY).endpoints(vec![endpoint(BASE)?])
        .map_err(|e| e.to_string())?.build().map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<UpdateInfo, String> {
    match updater(&app)?.check().await {
        Ok(Some(update)) => Ok(UpdateInfo { available: true, version: Some(update.version), notes: update.body }),
        Ok(None) => Ok(UpdateInfo { available: false, version: None, notes: None }),
        Err(e) => { let msg = e.to_string(); let _ = crate::preferences::append_log(&app, "updater", &msg); Err(msg) }
    }
}
#[tauri::command]
pub async fn install_update(app: AppHandle, expected_version: String) -> Result<(), String> {
    let pending = updater(&app)?.check().await.map_err(|e| e.to_string())?
        .ok_or("No update is available")?;
    if pending.version != expected_version { return Err("Update version has changed; check again".into()); }
    pending.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn channel_is_isolated() {
        assert_eq!(endpoint("https://example.public.blob.vercel-storage.com").unwrap().path(), "/hunia-cast/alpha/latest.json");
    }
    #[test] fn rejects_bad_origin() {
        for url in ["", "http://example.public.blob.vercel-storage.com", "https://example.com", "https://example.public.blob.vercel-storage.com/path", "https://example.public.blob.vercel-storage.com/?x=1"] {
            assert!(endpoint(url).is_err());
        }
    }
}

