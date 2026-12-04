//! The window's preferences and Aide's state, kept in one file in the app's
//! data directory rather than the webview's storage, so the app built for
//! release and the one run in development share them (F20-10,
//! docs/decisions/0018-window-state-in-a-file.md).

use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use tauri::{AppHandle, Manager};

const FILE: &str = "store.json";

/// What is kept, as the page wrote it, or None before anything was.
pub fn read(dir: &Path) -> Option<String> {
    fs::read_to_string(dir.join(FILE)).ok()
}

/// Replaces what is kept with `contents`, a JSON object, in one step,
/// readable only by the user.
pub fn write(dir: &Path, contents: &str) -> std::io::Result<()> {
    let parsed: serde_json::Value = serde_json::from_str(contents).map_err(std::io::Error::other)?;
    if !parsed.is_object() {
        return Err(std::io::Error::other("not a JSON object"));
    }
    fs::create_dir_all(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let temporary = dir.join(format!("{FILE}.tmp"));
    let mut out = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&temporary)?;
    out.write_all(contents.as_bytes())?;
    out.sync_all()?;
    fs::rename(&temporary, dir.join(FILE))
}

#[tauri::command]
pub async fn store_read(app: AppHandle) -> Result<Option<String>, String> {
    let dir = app.path().app_data_dir().map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || read(&dir)).await.map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn store_write(app: AppHandle, contents: String) -> Result<(), String> {
    let dir = app.path().app_data_dir().map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || write(&dir, &contents))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_an_object_only_the_user_reads_and_reads_it_back() {
        let dir = std::env::temp_dir().join(format!("quas-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(read(&dir), None);
        write(&dir, r#"{"quas.sidebarWidth":"240"}"#).unwrap();
        assert_eq!(read(&dir).as_deref(), Some(r#"{"quas.sidebarWidth":"240"}"#));
        assert_eq!(fs::metadata(dir.join(FILE)).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(write(&dir, "[1]").is_err());
        assert!(write(&dir, "{").is_err());
        assert_eq!(read(&dir).as_deref(), Some(r#"{"quas.sidebarWidth":"240"}"#));
        fs::remove_dir_all(&dir).unwrap();
    }
}
