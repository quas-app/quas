//! Receives agent status from the hooks installed by `quas hook install`.
//!
//! Each Quas terminal gets the socket path and its terminal id in its
//! environment. Hooks running inside it send one JSON line per event to the
//! socket (docs/formats/agent-hooks.md), and the app turns each into an
//! `agent-status` event for the page.

use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, thread};

use quas_core::hooks::{AgentStatus, HookMessage};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// Event the page listens to.
pub const STATUS_EVENT: &str = "agent-status";

const READ_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, Serialize)]
struct StatusPayload {
    terminal: u32,
    status: AgentStatus,
    /// The agent's session, kept so its tab can resume it (F20).
    session: Option<String>,
}

/// Path of the socket the app listens on.
pub struct HookSocket(pub PathBuf);

/// Listens on a socket only the user can open and forwards every status
/// change to the page.
pub fn listen(app: AppHandle) -> std::io::Result<PathBuf> {
    // Keep the path short: Unix socket paths are limited to about 100 bytes.
    let dir = std::env::temp_dir();
    remove_stale(&dir);
    let path = dir.join(format!("quas-{}.sock", std::process::id()));
    let _ = fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            receive(&app, stream);
        }
    });
    Ok(path)
}

pub fn remove(path: &Path) {
    let _ = fs::remove_file(path);
}

/// Removes sockets left by Quas processes that ended without cleaning up,
/// recognized by nobody listening on them any more.
fn remove_stale(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("quas-") && name.ends_with(".sock") && UnixStream::connect(entry.path()).is_err() {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn receive(app: &AppHandle, stream: UnixStream) {
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        let Ok(message) = serde_json::from_str::<HookMessage>(&line) else { continue };
        let (Ok(terminal), Some(status)) = (message.terminal.parse(), message.status()) else { continue };
        let session = message.session;
        let _ = app.emit(STATUS_EVENT, StatusPayload { terminal, status, session });
    }
}
