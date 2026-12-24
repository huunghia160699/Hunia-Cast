use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::PathBuf, sync::Mutex, time::{SystemTime, UNIX_EPOCH}};
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    pub auto_check_updates: bool,
    pub show_minimized: bool,
    pub refresh_seconds: u32,
}
impl Default for Preferences {
    fn default() -> Self {
        Self { auto_check_updates: true, show_minimized: true, refresh_seconds: 5 }
    }
}
fn validate(p: &Preferences) -> Result<(), String> {
    if !(3..=60).contains(&p.refresh_seconds) {
        return Err("Refresh interval must be 3–60 seconds".into());
    }
    Ok(())
}
fn app_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let path = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    Ok(path)
}
pub fn append_log(app: &AppHandle, component: &str, message: &str) -> Result<(), String> {
    let path = app_dir(app)?.join("hunia-cast.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() > 512 * 1024) {
        let _ = fs::remove_file(path.with_extension("previous.log"));
        let _ = fs::rename(&path, path.with_extension("previous.log"));
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let message = message.replace(['\r', '\n'], " ");
    let mut log = fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| e.to_string())?;
    writeln!(log, "{now} [{component}] {message}").map_err(|e| e.to_string())
}
#[tauri::command]
pub fn get_preferences(app: AppHandle, lock: State<'_, Mutex<()>>) -> Result<Preferences, String> {
    let _guard = lock.lock().map_err(|_| "Settings unavailable")?;
    let path = app_dir(&app)?.join("preferences.json");
    match fs::read_to_string(path) {
        Ok(s) => {
            let parsed = serde_json::from_str::<Preferences>(&s).map_err(|e| e.to_string());
            match parsed.and_then(|p| { validate(&p)?; Ok(p) }) {
                Ok(p) => Ok(p),
                Err(e) => { let _ = append_log(&app, "settings", &e); Err("Settings file is invalid; save new preferences to reset it".into()) }
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Preferences::default()),
        Err(e) => Err(e.to_string()),
    }
}
#[tauri::command]
pub fn save_preferences(app: AppHandle, lock: State<'_, Mutex<()>>, preferences: Preferences) -> Result<(), String> {
    validate(&preferences)?;
    let _guard = lock.lock().map_err(|_| "Settings unavailable")?;
    let dir = app_dir(&app)?;
    let temp = dir.join("preferences.tmp");
    let data = serde_json::to_vec_pretty(&preferences).map_err(|e| e.to_string())?;
    fs::write(&temp, data).map_err(|e| e.to_string())?;
    fs::rename(&temp, dir.join("preferences.json")).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn log_directory(app: AppHandle) -> Result<String, String> {
    Ok(app_dir(&app)?.to_string_lossy().into_owned())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn defaults_are_valid() { assert!(validate(&Preferences::default()).is_ok()); }
    #[test] fn limits_are_enforced() {
        for value in [0, 2, 61, u32::MAX] {
            assert!(validate(&Preferences { refresh_seconds: value, ..Default::default() }).is_err());
        }
        for value in [3, 60] {
            assert!(validate(&Preferences { refresh_seconds: value, ..Default::default() }).is_ok());
        }
    }
    #[test] fn settings_roundtrip() {
        let p = Preferences::default();
        assert_eq!(p, serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap());
    }
}
