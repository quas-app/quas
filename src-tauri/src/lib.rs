mod pty;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

use portable_pty::CommandBuilder;
use serde::Serialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, State};

use pty::PtySession;
use quas_core::{Workspace, Workspaces};

#[derive(Default)]
struct Terminals {
    next_id: AtomicU32,
    sessions: Mutex<HashMap<u32, PtySession>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExitMessage {
    exit_code: Option<u32>,
}

/// Starts the user's login shell in `cwd`, or in the home directory.
///
/// Output arrives on `channel` as raw bytes. When the shell exits, a final
/// JSON message `{ exitCode }` follows on the same channel, so it is ordered
/// after all output.
#[tauri::command]
fn terminal_open(
    app: AppHandle,
    terminals: State<Terminals>,
    cols: u16,
    rows: u16,
    cwd: Option<String>,
    channel: Channel<InvokeResponseBody>,
) -> Result<u32, String> {
    let id = terminals.next_id.fetch_add(1, Ordering::Relaxed);

    let output = channel.clone();
    // Hold the map while spawning: a program that exits at once must not have
    // `on_exit` remove it before it is inserted, or it would stay for good.
    let mut sessions = terminals.sessions.lock().unwrap();
    let session = PtySession::spawn(
        login_shell(cwd),
        pty::size(cols, rows),
        move |bytes| {
            let _ = output.send(InvokeResponseBody::Raw(bytes.to_vec()));
        },
        move |exit_code| {
            app.state::<Terminals>().sessions.lock().unwrap().remove(&id);
            if let Ok(json) = serde_json::to_string(&ExitMessage { exit_code }) {
                let _ = channel.send(InvokeResponseBody::Json(json));
            }
        },
    )?;

    sessions.insert(id, session);
    Ok(id)
}

#[tauri::command]
fn terminal_write(terminals: State<Terminals>, id: u32, data: String) -> Result<(), String> {
    match terminals.sessions.lock().unwrap().get_mut(&id) {
        Some(session) => session.write(data.as_bytes()),
        None => Err(format!("no terminal {id}")),
    }
}

#[tauri::command]
fn terminal_resize(terminals: State<Terminals>, id: u32, cols: u16, rows: u16) -> Result<(), String> {
    match terminals.sessions.lock().unwrap().get(&id) {
        Some(session) => session.resize(pty::size(cols, rows)),
        None => Err(format!("no terminal {id}")),
    }
}

/// Ends the terminal's program. Unknown ids are ignored.
#[tauri::command]
fn terminal_close(terminals: State<Terminals>, id: u32) {
    terminals.sessions.lock().unwrap().remove(&id);
}

/// Reports output bytes the terminal has rendered, letting more through.
#[tauri::command]
fn terminal_ack(terminals: State<Terminals>, id: u32, bytes: usize) {
    if let Some(session) = terminals.sessions.lock().unwrap().get(&id) {
        session.acknowledge(bytes);
    }
}

/// All workspaces, as `quas list` shows them.
#[tauri::command]
fn workspaces_list() -> Result<Vec<Workspace>, String> {
    Workspaces::from_env()
        .and_then(|workspaces| workspaces.list())
        .map_err(|error| error.to_string())
}

fn login_shell(cwd: Option<String>) -> CommandBuilder {
    // The default program is the user's shell, started as a login shell so it
    // loads the same PATH as a regular terminal app even when Quas is launched
    // from Finder or the Dock.
    let mut command = CommandBuilder::new_default_prog();
    if let Some(dir) = cwd.map(Into::into).or_else(|| std::env::var_os("HOME")) {
        command.cwd(dir);
    }
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    if std::env::var_os("LANG").is_none() {
        // Apps launched from Finder have no locale; without one, shells and
        // programs mishandle multibyte text such as Korean.
        command.env("LANG", "en_US.UTF-8");
    }
    command
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Terminals::default())
        // A page that (re)loads starts its own terminals, so end the ones the
        // previous page left behind instead of leaking their shells.
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started {
                webview.state::<Terminals>().sessions.lock().unwrap().clear();
            }
        })
        .invoke_handler(tauri::generate_handler![
            terminal_open,
            terminal_write,
            terminal_resize,
            terminal_ack,
            terminal_close,
            workspaces_list
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
