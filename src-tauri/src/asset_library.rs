// Managed media snapshots. No renderer-supplied filesystem paths enter here.
use std::{fs, io::{self, Write}, path::{Component, Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

pub fn root(base: &Path) -> io::Result<PathBuf> {
    let dir = base.join("assets");
    fs::create_dir_all(&dir)?;
    let canonical = dir.canonicalize()?;
    if canonical.parent() != Some(base.canonicalize()?.as_path()) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid asset directory"));
    }
    Ok(canonical)
}
fn valid_id(id: &str) -> bool {
    id.len() == 36 && id.bytes().enumerate().all(|(i,c)| if [8,13,18,23].contains(&i) {c == b'-'} else {c.is_ascii_hexdigit()})
}
fn invalid() -> io::Error { io::Error::new(io::ErrorKind::InvalidInput, "Invalid asset path") }

// A directory is published only when the entire file is copied and flushed.
// UUID directories preserve original filenames and prevent same-name collisions.
pub fn snapshot(base: &Path, id: &str, source: &Path) -> io::Result<PathBuf> {
    if !valid_id(id) { return Err(invalid()); }
    let name = source.file_name().ok_or_else(invalid)?;
    let root = root(base)?;
    let dest_dir = root.join(id);
    let dest = dest_dir.join(name);
    if dest_dir.exists() {
        // Reopening an existing scenario is idempotent: do not copy it again.
        let actual_dir = dest_dir.canonicalize()?;
        let actual = dest.canonicalize()?;
        if actual_dir != dest_dir || actual.parent() != Some(actual_dir.as_path()) || !actual.is_file() {
            return Err(invalid());
        }
        return Ok(actual);
    }
    let source = source.canonicalize()?;
    let before = fs::metadata(&source)?;
    if !before.is_file() || before.len()==0 { return Err(invalid()); }
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let stage = root.join(format!(".import-{id}-{}-{nonce}", std::process::id()));
    fs::create_dir(&stage)?;
    let result = (|| {
        let staged = stage.join(name);
        // Native Windows copy preserves file streams (including Zone.Identifier).
        let copied = fs::copy(&source, &staged)?;
        let after = fs::metadata(&source)?;
        if copied != before.len() || copied != after.len() || before.modified().ok() != after.modified().ok() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Tệp gốc thay đổi khi đang sao chép"));
        }
        let mut permissions = fs::metadata(&staged)?.permissions();
        if permissions.readonly() {
            #[cfg(windows)]
            permissions.set_readonly(false);
            #[cfg(unix)]
            { use std::os::unix::fs::PermissionsExt; permissions.set_mode(permissions.mode() | 0o200); }
            fs::set_permissions(&staged, permissions)?;
        }
        fs::OpenOptions::new().write(true).open(&staged)?.sync_all()?;
        fs::rename(&stage, &dest_dir)?;
        Ok(dest)
    })();
    if result.is_err() { let _ = fs::remove_dir_all(&stage); }
    result
}

// Only an exact assets/UUID/filename relative path is accepted. A missing
// legacy absolute reference can be retained until its source is available again.
pub fn resolve_saved(base: &Path, id: &str, saved: &Path) -> io::Result<PathBuf> {
    if !valid_id(id) { return Err(invalid()); }
    if saved.is_absolute() { return Ok(saved.to_owned()); }
    let parts: Vec<_> = saved.components().collect();
    if parts.len() != 3 || parts[0] != Component::Normal("assets".as_ref()) ||
        parts[1] != Component::Normal(id.as_ref()) || !matches!(parts[2], Component::Normal(_)) {
        return Err(invalid());
    }
    Ok(base.join(saved))
}
pub fn saved_path(base: &Path, path: &Path) -> PathBuf {
    path.strip_prefix(base).ok().map(Path::to_owned).or_else(||base.canonicalize().ok().and_then(|b| path.strip_prefix(b).ok().map(Path::to_owned)))
        .filter(|p| p.starts_with("assets")).unwrap_or_else(|| path.to_owned())
}

// Same-directory staged write; replacing the previous manifest is one rename.
pub fn atomic_write(dest: &Path, body: &[u8]) -> io::Result<()> {
    let temp = dest.with_extension("tmp");
    let result = (|| {
        let mut file = fs::File::create(&temp)?;
        file.write_all(body)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, dest)
    })();
    if result.is_err() { let _ = fs::remove_file(temp); }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "11111111-1111-4111-8111-111111111111";
    const B: &str = "22222222-2222-4222-8222-222222222222";
    struct Sandbox(PathBuf);
    impl Sandbox {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("hunia-assets-test-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
            fs::create_dir_all(&dir).unwrap(); Self(dir)
        }
    }
    impl Drop for Sandbox { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    #[test] fn media_survives_original_removal_and_reopen() {
        let tmp = Sandbox::new(); let original = tmp.0.join("Chào cờ.mp4");
        fs::write(&original, b"video bytes").unwrap();
        let copy = snapshot(&tmp.0,A,&original).unwrap();
        assert_eq!(fs::read(&original).unwrap(), b"video bytes");
        fs::remove_file(&original).unwrap();
        assert_eq!(fs::read(&copy).unwrap(), b"video bytes");
        let relative = saved_path(&tmp.0,&copy);
        assert_eq!(relative,PathBuf::from("assets").join(A).join("Chào cờ.mp4"));
        assert_eq!(snapshot(&tmp.0,A,&resolve_saved(&tmp.0,A,&relative).unwrap()).unwrap(),copy);
    }
    #[test] fn same_filename_isolated_and_invalid_path_rejected() {
        let tmp = Sandbox::new(); let original=tmp.0.join("same.mp4");
        fs::write(&original,b"one").unwrap();
        let first=snapshot(&tmp.0,A,&original).unwrap();
        fs::write(&original,b"two").unwrap();
        let second=snapshot(&tmp.0,B,&original).unwrap();
        assert_eq!(fs::read(first).unwrap(),b"one");assert_eq!(fs::read(second).unwrap(),b"two");
        assert!(resolve_saved(&tmp.0,A,&PathBuf::from("assets").join(B).join("same.mp4")).is_err());
        assert!(resolve_saved(&tmp.0,A,Path::new("../secret")).is_err());
        assert!(snapshot(&tmp.0,"../escape",&original).is_err());
    }
    #[test] fn failed_copy_is_not_published_and_manifest_replaces_atomically() {
        let tmp=Sandbox::new();
        assert!(snapshot(&tmp.0,A,&tmp.0.join("missing.mp4")).is_err());
        assert!(!tmp.0.join("assets").join(A).exists());
        let path=tmp.0.join("scenario.json");
        atomic_write(&path,b"first").unwrap();atomic_write(&path,b"second").unwrap();
        assert_eq!(fs::read(path).unwrap(),b"second");
        assert!(!tmp.0.join("scenario.tmp").exists());
    }
}
