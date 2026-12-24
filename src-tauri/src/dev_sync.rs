// The launcher and the debug app share a per-session, exclusive file lock.
// A release build never reads the environment nor creates any sync files.
#[cfg(debug_assertions)]
mod debug {
    use std::{fs, path::PathBuf, sync::Mutex};
    static HELD: Mutex<Option<PathBuf>> = Mutex::new(None);

    pub fn hold_projection() -> Result<(), String> {
        let Some(path) = std::env::var_os("HUNIA_CAST_DEV_SYNC_LOCK") else { return Ok(()); };
        let mut held = HELD.lock().map_err(|_| "Dev sync lock unavailable")?;
        if held.is_some() { return Ok(()); }
        let path = PathBuf::from(path);
        fs::OpenOptions::new().create_new(true).write(true).open(&path)
            .map_err(|_| "Dev đang đồng bộ mã nguồn. Hãy thử trình chiếu lại sau vài giây.")?;
        *held = Some(path);
        Ok(())
    }

    pub fn release_projection() {
        if let Ok(mut held) = HELD.lock() {
            if let Some(path) = held.take() { let _ = fs::remove_file(path); }
        }
    }
}
#[cfg(debug_assertions)]
pub use debug::{hold_projection, release_projection};

#[cfg(not(debug_assertions))]
pub fn hold_projection() -> Result<(), String> { Ok(()) }
#[cfg(not(debug_assertions))]
pub fn release_projection() {}
