mod agent;
mod aide;
mod daemon;
#[cfg(debug_assertions)]
mod dev;
mod drops;
mod input_source;
mod kept;
mod menu;
mod notice;
mod process;
mod pty;
mod quasd;
mod refresh_rate;
mod usage;
mod system_quit;
mod zsh;

use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use portable_pty::CommandBuilder;
use serde::Serialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, State};

use quas_core::agents::{self, Agent};
use quas_core::hooks;
use quas_core::repos;
use quas_core::shell;
use quas_core::{ErrorKind, Workspace, Workspaces};

#[derive(Default)]
struct Terminals {
    next_id: AtomicU32,
    sessions: Mutex<HashMap<u32, Terminal>>,
    /// Ids of terminals the page let go of as it reloaded, by the tab's id:
    /// the tab showing its program again gets its terminal id back (F43-3).
    detached: Mutex<HashMap<String, u32>>,
    /// The last hook reported for a tab no terminal here shows yet, as
    /// quasd sends what agents reported meanwhile before tabs come back:
    /// told the page once its terminal opens (F43-9).
    pending_hooks: Mutex<HashMap<String, hooks::HookMessage>>,
}

impl Terminals {
    /// Where a hook goes: to the terminal showing the tab it names, by its
    /// id here, or kept for that tab until it opens (F43-9).
    fn route_hook(&self, message: hooks::HookMessage) -> Option<(u32, hooks::HookMessage)> {
        let id = self.sessions.lock().unwrap().iter().find_map(|(id, terminal)| (terminal.key == message.terminal).then_some(*id));
        daemon::trace(|| format!("{}: hook {}, {}", message.terminal, message.event, id.map_or("kept for its tab".into(), |id| format!("to terminal {id}"))));
        match id {
            Some(id) => Some((id, message)),
            None => {
                self.pending_hooks.lock().unwrap().insert(message.terminal.clone(), message);
                None
            }
        }
    }

    /// Where a hook report goes: to terminal `id` when its tab is shown, and
    /// to the page by the tab's id either way, so a tab not opened shows its
    /// notifications and ring too (F49-1). Kept as well for its tab (F43-9).
    fn report(&self, message: hooks::HookMessage) -> (Option<u32>, hooks::HookMessage) {
        match self.route_hook(message.clone()) {
            Some((id, message)) => (Some(id), message),
            None => (None, message),
        }
    }

    /// Lets go of terminal `id`, its program running on in quasd, keeping
    /// its id for its tab (F43-3).
    fn detach(&self, id: u32, terminal: Option<Terminal>) {
        if let Some(Terminal { key, terminal }) = terminal {
            terminal.detach();
            self.detached.lock().unwrap().insert(key, id);
        }
    }
}

/// A tab's terminal, which quasd runs under the tab's id (F43-2, F20-9).
struct Terminal {
    key: String,
    terminal: quasd::Terminal,
}

/// What terminal_open answers: the terminal's id, and whether the program
/// was running already, shown again rather than started (F43-2).
#[derive(Serialize)]
struct Opened {
    id: u32,
    running: bool,
    /// The agent's session as its hooks last reported it while no app
    /// showed it, such as after /clear (F43-9).
    session: Option<String>,
}

/// Sent on a terminal's channel before the output of a program shown
/// again, so the page clears what it drew for it meanwhile (F43-5).
#[derive(Serialize)]
struct Running {
    running: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExitMessage {
    exit_code: Option<u32>,
}

/// Starts a tab's program in `cwd`, or in the home directory: the user's login
/// shell, or the agent with id `agent`, resuming `session` when given (see
/// [`tab_command`]). With quasd, `key` is the program's: a program still
/// running under it is shown again instead (F43).
///
/// Output arrives on `channel` as raw bytes, after `{ running: true }` for a
/// program shown again. When the program exits, a final JSON message
/// `{ exitCode }` follows on the same channel, so it is ordered after all
/// output.
#[tauri::command]
// Tauri passes each argument by name from the page, so they stay separate.
#[allow(clippy::too_many_arguments)]
fn terminal_open(
    app: AppHandle,
    terminals: State<Terminals>,
    quasd: State<quasd::Quasd>,
    cols: u16,
    rows: u16,
    cwd: Option<String>,
    agent: Option<String>,
    session: Option<String>,
    key: String,
    shown: Option<String>,
    channel: Channel<InvokeResponseBody>,
) -> Result<Opened, String> {
    let agent = match agent {
        Some(id) => Some(agents::find(&id).ok_or_else(|| format!("unknown agent {id}"))?),
        None => None,
    };
    let reused = terminals.detached.lock().unwrap().remove(&key);
    let id = reused.unwrap_or_else(|| terminals.next_id.fetch_add(1, Ordering::Relaxed));

    let zsh = app.state::<ZshIntegration>();
    // Its hooks report through quasd, naming the tab, which outlives this
    // app's terminal ids (F43-9).
    let command = tab_command(agent, session.as_deref(), cwd, &key, &quasd.hooks_path(), zsh.0.as_deref());
    let notice = channel.clone();
    let output = channel.clone();
    let on_data = move |bytes: &[u8]| {
        let _ = output.send(InvokeResponseBody::Raw(bytes.to_vec()));
    };
    let ended = app.clone();
    let on_exit = move |exit_code| {
        ended.state::<Terminals>().sessions.lock().unwrap().remove(&id);
        // Programs ended by quitting did not exit on their own: telling the
        // page would close their tabs, and drop them from what is kept
        // for the next start (F20, F26).
        if ended.state::<Quit>().confirmed.load(Ordering::SeqCst) {
            return;
        }
        if let Ok(json) = serde_json::to_string(&ExitMessage { exit_code }) {
            let _ = channel.send(InvokeResponseBody::Json(json));
        }
    };

    let (terminal, running) = quasd.open(&key, &command, cols, rows, shown)?;
    if running && let Ok(json) = serde_json::to_string(&Running { running }) {
        let _ = notice.send(InvokeResponseBody::Json(json));
    }
    // Listed before it listens: a program that ends at once must find it
    // to remove.
    let mut sessions = terminals.sessions.lock().unwrap();
    terminal.listen(on_data, on_exit)?;
    let session = terminals
        .pending_hooks
        .lock()
        .unwrap()
        .remove(&key)
        .and_then(|message| message.session);
    sessions.insert(id, Terminal { key, terminal });
    Ok(Opened {
        id,
        running,
        session,
    })
}

#[tauri::command]
fn terminal_write(terminals: State<Terminals>, id: u32, data: String) -> Result<(), String> {
    match terminals.sessions.lock().unwrap().get_mut(&id) {
        Some(Terminal { terminal, .. }) => terminal.write(data.as_bytes()),
        None => Err(format!("no terminal {id}")),
    }
}

#[tauri::command]
fn terminal_resize(terminals: State<Terminals>, id: u32, cols: u16, rows: u16) -> Result<(), String> {
    match terminals.sessions.lock().unwrap().get(&id) {
        Some(Terminal { terminal, .. }) => terminal.resize(cols, rows),
        None => Err(format!("no terminal {id}")),
    }
}

/// Ends the terminal's program. Unknown ids are ignored.
#[tauri::command]
fn terminal_close(terminals: State<Terminals>, id: u32) {
    let terminal = terminals.sessions.lock().unwrap().remove(&id);
    if let Some(Terminal { terminal, .. }) = terminal {
        terminal.close();
    }
}

/// Lets go of a terminal as the page showing it goes (F43-3): quasd's
/// program runs on for the tab to show again, the app's own ends.
#[tauri::command]
fn terminal_detach(terminals: State<Terminals>, id: u32) {
    let terminal = terminals.sessions.lock().unwrap().remove(&id);
    terminals.detach(id, terminal);
}

/// Which of `paths` are checkouts that can run as Quas: of the repository a
/// development build was built from (D1-2). None in a packaged Quas.
#[tauri::command]
async fn dev_checkouts(paths: Vec<String>) -> Vec<String> {
    #[cfg(debug_assertions)]
    return blocking(move || dev::same_source(paths)).await;
    #[cfg(not(debug_assertions))]
    {
        let _ = paths;
        Vec::new()
    }
}

/// Runs `checkout` as Quas once this Quas has quit, which the page does
/// right after (D1-3). Refused in a packaged Quas.
#[tauri::command]
fn dev_run_as_quas(checkout: String) -> Result<(), String> {
    #[cfg(debug_assertions)]
    return dev::run_as_quas(&checkout);
    #[cfg(not(debug_assertions))]
    {
        let _ = checkout;
        Err("only development builds run a checkout as Quas".into())
    }
}

/// Refuses to remove `dir`, named `what`, when it holds the checkout a
/// development build was built from (D1-6).
fn keep_source(dir: &std::path::Path, what: &str) -> Result<(), ActionError> {
    #[cfg(debug_assertions)]
    if dev::holds_source(dir) {
        return Err(ActionError {
            kind: ErrorKind::Other,
            message: format!("Quas is running from {what}; run another as Quas first"),
        });
    }
    let _ = (dir, what);
    Ok(())
}

/// Dropped `paths` as a tab's programs can read them: files only this app
/// may read copied where they can (F30-4).
#[tauri::command]
async fn drop_paths(paths: Vec<String>) -> Vec<String> {
    blocking(move || drops::readable(paths, &std::env::temp_dir().join("quas-drops"))).await
}

/// Opens `path` in Finder (F29-2).
#[tauri::command]
async fn open_in_finder(path: String) -> Result<(), String> {
    std::process::Command::new("open").arg(&path).status().map_err(|error| error.to_string()).and_then(|status| {
        if status.success() { Ok(()) } else { Err(format!("could not open {path}")) }
    })
}

/// Opens a link from what an agent or Aide wrote in the default browser, or
/// mail app; only web and mail links, never a file or an app's scheme.
#[tauri::command]
async fn open_link(url: String) -> Result<(), String> {
    if !is_web_link(&url) {
        return Err(format!("not a web link: {url}"));
    }
    std::process::Command::new("open").arg(&url).status().map_err(|error| error.to_string()).map(|_| ())
}

fn is_web_link(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    ["https://", "http://", "mailto:"].iter().any(|scheme| lower.starts_with(scheme))
}

/// Puts `text` on the clipboard, for menu items the page runs outside a
/// key press, where the webview's clipboard is not available (F29).
#[tauri::command]
async fn clipboard_write(text: String) -> Result<(), String> {
    use std::io::Write as _;
    let mut child = std::process::Command::new("pbcopy")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let written = child.stdin.take().map(|mut stdin| stdin.write_all(text.as_bytes())).transpose();
    // Waited for even when writing failed, so no pbcopy is left behind.
    child.wait().map_err(|error| error.to_string())?;
    written.map(|_| ()).map_err(|error| error.to_string())
}

/// The clipboard's text, for Paste in a terminal's menu (F29-3).
#[tauri::command]
async fn clipboard_read() -> Result<String, String> {
    let output = std::process::Command::new("pbpaste").output().map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Where Quas's zsh startup files are, when they could be written (F24-5).
struct ZshIntegration(Option<std::path::PathBuf>);

/// Quitting, which asks the page first (F26).
#[derive(Default)]
struct Quit {
    /// Set once Quas may quit.
    confirmed: std::sync::atomic::AtomicBool,
    /// When the page was asked, and whether it has answered since.
    asked: Mutex<Option<(Instant, bool)>>,
}

/// How long the page may take to answer before a further Quit quits (F26-4).
const QUIT_ANSWER_WAIT: Duration = Duration::from_secs(2);

/// Asks the page whether to quit, as `quit-requested`. A question the page
/// has not answered for a while means it cannot, and Quas quits.
/// Opens the Settings window, or brings it to the front when it is open
/// (F52-1). It opens at its own place, kept as the main window's is, and
/// closes on its own, leaving the main window as it was (F52-4). Only in
/// development builds until Settings has a first section (ADR 0014).
fn open_settings(app: &AppHandle) {
    if !cfg!(debug_assertions) {
        return;
    }
    if let Some(window) = app.get_webview_window(SETTINGS_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let built = tauri::WebviewWindowBuilder::new(app, SETTINGS_WINDOW, tauri::WebviewUrl::App("settings".into()))
        .title("Settings")
        .inner_size(560.0, 420.0)
        .min_inner_size(420.0, 240.0)
        .build();
    if let Ok(window) = built {
        let _ = window.set_focus();
    }
}

/// The Settings window's label.
const SETTINGS_WINDOW: &str = "settings";

/// Whether the Settings window has the keyboard, so menu keys meant for
/// the main window leave it alone.
fn settings_focused(app: &AppHandle) -> bool {
    app.get_webview_window(SETTINGS_WINDOW).is_some_and(|window| window.is_focused().unwrap_or(false))
}

/// Opens Settings, as the sidebar's button asks (F52-6).
#[tauri::command]
fn settings_open(app: AppHandle) {
    open_settings(&app);
}

/// Whether this build offers Settings yet (F52-1).
#[tauri::command]
fn settings_available() -> bool {
    cfg!(debug_assertions)
}

fn request_quit(app: &AppHandle) {
    let quit = app.state::<Quit>();
    let mut asked = quit.asked.lock().unwrap();
    if let Some((at, false)) = *asked
        && at.elapsed() >= QUIT_ANSWER_WAIT
    {
        drop(asked);
        return quit_now(app);
    }
    asked.get_or_insert((Instant::now(), false));
    drop(asked);
    let _ = app.emit("quit-requested", ());
}

/// Whether quitting was confirmed, so Quas may end now (F26, F43-7).
fn quit_confirmed(app: &AppHandle) -> bool {
    app.state::<Quit>().confirmed.load(Ordering::SeqCst)
}

fn quit_now(app: &AppHandle) {
    app.state::<Quit>().confirmed.store(true, Ordering::SeqCst);
    // Quitting ends every program, quasd's included (F43-6).
    app.state::<quasd::Quasd>().quit();
    app.exit(0);
}

/// The commands running in the foreground of terminals `ids`, which quitting
/// stops (F26-1). Asking for them answers the quit question.
#[tauri::command]
fn quit_jobs(app: AppHandle, ids: Vec<u32>) -> Vec<(u32, String)> {
    if let Some((_, answered)) = app.state::<Quit>().asked.lock().unwrap().as_mut() {
        *answered = true;
    }
    let jobs: Vec<(u32, Option<i32>)> = app
        .state::<Terminals>()
        .sessions
        .lock()
        .unwrap()
        .iter()
        .filter(|(id, _)| ids.contains(id))
        .map(|(id, Terminal { terminal, .. })| (*id, terminal.foreground().job))
        .collect();
    jobs.into_iter()
        .filter_map(|(id, job)| {
            let job = job?;
            Some((id, process::offered_command(job).unwrap_or_else(|| "a program".to_owned())))
        })
        .collect()
}

/// The user chose not to quit.
#[tauri::command]
fn quit_cancel(app: AppHandle) {
    *app.state::<Quit>().asked.lock().unwrap() = None;
}

/// Quits, once the page has kept what it keeps.
#[tauri::command]
fn quit_confirm(app: AppHandle) {
    quit_now(&app);
}

/// Ends this Quas for another to show its tabs, as Run This as Quas does:
/// unlike quitting, programs in quasd run on (F43, D1-3).
#[tauri::command]
fn quit_restarting(app: AppHandle) {
    app.state::<Quit>().confirmed.store(true, Ordering::SeqCst);
    app.exit(0);
}

/// Puts the window where it was left (F42-2): its kept position, size and
/// full screen, then, when it was zoomed, filling the screen at once rather
/// than by the system's animated zoom (F42-4).
fn restore_place(window: &tauri::WebviewWindow) {
    use tauri_plugin_window_state::{AppHandleExt, StateFlags, WindowExt};
    let _ = window.restore_state(WINDOW_STATE.difference(StateFlags::MAXIMIZED));
    let app = window.app_handle();
    let Ok(dir) = app.path().app_config_dir() else { return };
    let kept = std::fs::read(dir.join(app.filename())).ok().and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
    let zoomed = kept.and_then(|kept| kept.get(window.label())?.get("maximized")?.as_bool()).unwrap_or(false);
    if zoomed {
        fills_screen(window);
    }
}

/// Makes the window fill its screen but the menu bar and Dock, as zooming
/// does, without animating.
#[cfg(target_os = "macos")]
fn fills_screen(window: &tauri::WebviewWindow) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use objc2_foundation::NSRect;
    let Ok(ns_window) = window.ns_window() else { return };
    let ns_window = ns_window as *mut AnyObject;
    // SAFETY: the window's NSWindow, alive as long as the window, on the main
    // thread during setup; screen may be nil, checked before use.
    unsafe {
        let screen: *mut AnyObject = msg_send![ns_window, screen];
        if screen.is_null() {
            return;
        }
        let frame: NSRect = msg_send![screen, visibleFrame];
        let _: () = msg_send![ns_window, setFrame: frame, display: true];
    }
}

#[cfg(not(target_os = "macos"))]
fn fills_screen(window: &tauri::WebviewWindow) {
    let _ = window.maximize();
}

/// Shows and hides the window without the system growing it into place
/// or shrinking it away (F42-4).
#[cfg(target_os = "macos")]
fn appears_at_once(window: &tauri::WebviewWindow) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    /// NSWindowAnimationBehaviorNone.
    const NO_ANIMATION: isize = 2;
    let Ok(ns_window) = window.ns_window() else { return };
    // SAFETY: the window's NSWindow, alive as long as the window, on the
    // main thread during setup; setAnimationBehavior: takes an NSInteger.
    unsafe {
        let _: () = msg_send![ns_window as *mut AnyObject, setAnimationBehavior: NO_ANIMATION];
    }
}

#[cfg(not(target_os = "macos"))]
fn appears_at_once(_window: &tauri::WebviewWindow) {}

/// Where terminal tabs' screens are kept (F23).
fn kept_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().app_data_dir().map(|dir| dir.join("terminals")).map_err(|error| error.to_string())
}

/// Keeps what terminal `id` shows, `screen`, for the tab `key`, with its
/// shell's directory and the command running in the foreground, `typed`
/// as the shell reported it when it did (F23, F24).
/// A terminal that has ended keeps nothing.
#[tauri::command]
async fn terminal_keep(app: AppHandle, id: u32, key: String, screen: String, typed: Option<String>) -> Result<(), String> {
    let foreground = match app.state::<Terminals>().sessions.lock().unwrap().get(&id) {
        Some(Terminal { terminal, .. }) => terminal.foreground(),
        None => return Ok(()),
    };
    let dir = kept_dir(&app)?;
    blocking(move || {
        // A save that started before the tab closed must not bring its file
        // back after terminal_forget deleted it.
        let forgotten = FORGOTTEN.lock().unwrap();
        if forgotten.contains(&key) {
            return Ok(());
        }
        let kept = kept::Kept {
            saved_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_millis() as u64),
            screen,
            cwd: foreground.cwd.map(|cwd| cwd.to_string_lossy().into_owned()),
            // The line as typed, which the shell reported, else what the
            // job's process was started with (F24-4).
            command: foreground.job.and_then(|job| {
                typed.as_deref().and_then(shell::typed_command).or_else(|| process::offered_command(job))
            }),
        };
        kept::save(&dir, &key, &kept).map_err(|error| error.to_string())
    })
    .await
}

/// Keys of closed tabs, whose kept files must not be written again.
static FORGOTTEN: std::sync::LazyLock<Mutex<std::collections::HashSet<String>>> =
    std::sync::LazyLock::new(Default::default);

/// What was kept for the tab `key`, if anything.
#[tauri::command]
async fn terminal_kept(app: AppHandle, key: String) -> Result<Option<kept::Kept>, String> {
    let dir = kept_dir(&app)?;
    Ok(blocking(move || kept::load(&dir, &key)).await)
}

/// Deletes what was kept for the tabs `keys`, which have closed.
#[tauri::command]
async fn terminal_forget(app: AppHandle, keys: Vec<String>) -> Result<(), String> {
    let dir = kept_dir(&app)?;
    blocking(move || {
        let mut forgotten = FORGOTTEN.lock().unwrap();
        for key in keys {
            kept::remove(&dir, &key);
            forgotten.insert(key);
        }
    })
    .await;
    Ok(())
}

/// Deletes what was kept for tabs other than `keys`, once old (F23-3).
#[tauri::command]
async fn terminal_prune(app: AppHandle, keys: Vec<String>) -> Result<(), String> {
    let dir = kept_dir(&app)?;
    blocking(move || kept::prune(&dir, &keys.into_iter().collect(), kept::UNREFERENCED_FOR)).await;
    Ok(())
}

/// Reports output bytes the terminal has rendered, letting more through.
#[tauri::command]
fn terminal_ack(terminals: State<Terminals>, id: u32, bytes: usize) {
    if let Some(Terminal { terminal, .. }) = terminals.sessions.lock().unwrap().get(&id) {
        terminal.acknowledge(bytes);
    }
}

// Commands that touch git or the file system are `async` and run their work
// on a blocking thread. Tauri runs other commands on the main thread, where
// slow work such as `git fetch` would freeze the window.

/// Runs `work` off the main thread.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .expect("blocking command panicked")
}

/// All workspaces, as `quas list` shows them.
#[tauri::command]
async fn workspaces_list() -> Result<Vec<Workspace>, String> {
    blocking(|| {
        Workspaces::from_env()
            .and_then(|workspaces| workspaces.list())
            .map_err(|error| error.to_string())
    })
    .await
}

/// The directory the repository picker lists, so looking in the ones it
/// left stops (F10-7).
#[derive(Default)]
struct Browsing(std::sync::Arc<Mutex<std::path::PathBuf>>);

/// The subdirectories of `path`, which may start with `~`, marked as
/// repositories or directories (F10).
#[tauri::command]
async fn directory_list(browsing: State<'_, Browsing>, path: String) -> Result<Vec<repos::Entry>, String> {
    let browsing = std::sync::Arc::clone(&browsing.0);
    blocking(move || {
        let dir = repos::expand_home(&path).map_err(|error| error.to_string())?;
        *browsing.lock().unwrap() = dir.clone();
        repos::list(&dir).map_err(|error| error.to_string())
    })
    .await
}

/// Whether directory `path` holds a repository at any depth, looked for
/// while its parent is still the one listed (F10-7). `~/Library` is not
/// looked in.
#[tauri::command]
async fn directory_holds_repository(browsing: State<'_, Browsing>, path: String) -> Result<bool, String> {
    let browsing = std::sync::Arc::clone(&browsing.0);
    blocking(move || {
        let dir = std::path::PathBuf::from(path);
        let parent = dir.parent().map(std::path::Path::to_path_buf);
        let library = repos::expand_home("~/Library").ok();
        let left_out: Vec<std::path::PathBuf> = library.into_iter().collect();
        let keep_going = || parent.as_ref() == Some(&*browsing.lock().unwrap());
        Ok(repos::holds_repository(&dir, &left_out, &keep_going))
    })
    .await
}

/// Why `branch` cannot be the new branch of the repositories' worktrees, as
/// far as they know without fetching (F11).
#[tauri::command]
async fn branch_problem(repos: Vec<String>, branch: String) -> Option<String> {
    blocking(move || {
        let repos: Vec<std::path::PathBuf> = repos.into_iter().map(Into::into).collect();
        quas_core::branch_problem(&repos, &branch).map(|error| error.to_string())
    })
    .await
}

/// The branches a new branch of the repository can start from, as `quas
/// branches` lists them (F12).
#[tauri::command]
async fn repo_branches(path: String) -> Result<Vec<quas_core::branches::BranchEntry>, String> {
    blocking(move || quas_core::branches::list(std::path::Path::new(&path)).map_err(|error| error.to_string())).await
}

/// A failure the page can show next to the input it is about.
#[derive(Serialize)]
struct ActionError {
    kind: ErrorKind,
    message: String,
}

impl From<quas_core::Error> for ActionError {
    fn from(error: quas_core::Error) -> Self {
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

/// Creates a workspace like `quas new`.
#[tauri::command]
async fn workspace_create(name: String, repos: Vec<String>, branch: Option<String>) -> Result<Workspace, ActionError> {
    blocking(move || {
        let repos: Vec<std::path::PathBuf> = repos.into_iter().map(Into::into).collect();
        let branch = branch.filter(|branch| !branch.trim().is_empty());
        Ok(Workspaces::from_env()?.create(&name, &repos, branch.as_deref())?)
    })
    .await
}

/// Adds repositories to a workspace like `quas add`.
#[tauri::command]
async fn workspace_add(name: String, repos: Vec<String>, branch: Option<String>) -> Result<Workspace, ActionError> {
    blocking(move || {
        let repos: Vec<std::path::PathBuf> = repos.into_iter().map(Into::into).collect();
        let branch = branch.filter(|branch| !branch.trim().is_empty());
        Ok(Workspaces::from_env()?.add(&name, &repos, branch.as_deref())?)
    })
    .await
}

/// The state of each worktree at `paths`, in order; None where it cannot be read (F38).
#[tauri::command]
async fn repo_statuses(paths: Vec<String>) -> Vec<Option<quas_core::RepoStatus>> {
    blocking(move || paths.iter().map(|path| quas_core::repo_status(std::path::Path::new(path)).ok()).collect()).await
}

/// Names of the workspace's repositories with uncommitted changes.
#[tauri::command]
async fn workspace_uncommitted(name: String) -> Result<Vec<String>, ActionError> {
    blocking(move || Ok(quas_core::uncommitted(&Workspaces::from_env()?.get(&name)?))).await
}

/// Removes some repositories from a workspace like `quas rm <name> <repo>...`.
#[tauri::command]
async fn workspace_remove_repos(name: String, repos: Vec<String>, force: bool) -> Result<Workspace, ActionError> {
    blocking(move || {
        let workspaces = Workspaces::from_env()?;
        for worktree in workspaces.get(&name)?.repos.iter().filter(|worktree| repos.contains(&worktree.name)) {
            keep_source(&worktree.path, &worktree.name)?;
        }
        Ok(workspaces.remove_repos(&name, &repos, force)?.0)
    })
    .await
}

/// Removes a workspace like `quas rm`, with `--force` when `force` is set.
#[tauri::command]
async fn workspace_remove(name: String, force: bool) -> Result<(), ActionError> {
    blocking(move || {
        let workspaces = Workspaces::from_env()?;
        keep_source(&workspaces.get(&name)?.path, "this workspace")?;
        Ok(workspaces.remove(&name, force).map(|_| ())?)
    })
    .await
}

/// Why `name` cannot name a new workspace, or nothing when it can.
#[tauri::command]
async fn workspace_name_problem(name: String) -> Option<String> {
    blocking(move || {
        // A setup error is no problem with the name; creating reports it.
        let workspaces = Workspaces::from_env().ok()?;
        workspaces.check_new_name(&name).err().map(|error| error.to_string())
    })
    .await
}

/// What the hooks an agent tab passes run (F22): `quas-app hook` forwards
/// the event on stdin to the app, as `quas hook` does, and always succeeds.
/// Runs quasd on the socket given, until it has nothing left to serve (F43).
pub fn run_daemon() {
    let Some(path) = std::env::args_os().nth(2) else {
        eprintln!("quasd: no socket given");
        std::process::exit(2);
    };
    if let Err(error) = daemon::run(std::path::Path::new(&path), daemon::Limits::default()) {
        eprintln!("quasd: {error}");
        std::process::exit(1);
    }
}

pub fn forward_hook() {
    let mut input = String::new();
    let _ = std::io::stdin().take(1 << 20).read_to_string(&mut input);
    let socket = std::env::var_os(hooks::SOCKET_ENV).filter(|value| !value.is_empty());
    let terminal = std::env::var(hooks::TERMINAL_ENV).ok().filter(|value| !value.is_empty());
    let _ = hooks::forward(&input, socket.as_deref().map(std::path::Path::new), terminal.as_deref());
}

/// Quas's settings for an agent to take with one run, running this
/// executable: its status line (F51), and its hooks unless they are installed
/// in the user's settings, so no event arrives twice (F22-1).
fn hook_settings() -> Option<String> {
    let installed = hooks::settings_path().and_then(|settings| hooks::is_installed(&settings)).unwrap_or(false);
    let app = std::env::current_exe().ok()?;
    Some(hooks::settings_json(&app, !installed))
}

/// What the status line an agent tab passes runs (F51): `quas-app
/// status-line` passes Claude's usage on to the app, then runs the user's own
/// status line with the same input and prints what it prints.
pub fn status_line() {
    let mut input = String::new();
    let _ = std::io::stdin().take(1 << 20).read_to_string(&mut input);
    let socket = std::env::var_os(hooks::SOCKET_ENV).filter(|value| !value.is_empty());
    let terminal = std::env::var(hooks::TERMINAL_ENV).ok().filter(|value| !value.is_empty());
    let _ = hooks::forward_usage(&input, socket.as_deref().map(std::path::Path::new), terminal.as_deref());
    let Some(next) = std::env::var(hooks::STATUS_LINE_NEXT_ENV).ok().filter(|command| !command.trim().is_empty()) else { return };
    let child = std::process::Command::new("/bin/sh")
        .args(["-c", &next])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .spawn();
    if let Ok(mut child) = child {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = std::io::Write::write_all(&mut stdin, input.as_bytes());
        }
        let _ = child.wait();
    }
}

/// The agents a tab can run, in the order the app offers them.
#[tauri::command]
fn agents_list() -> Vec<Agent> {
    agents::BUILT_IN.to_vec()
}

/// Variables naming the terminal Quas was started from, left out of tabs (F1-2).
const INHERITED_TERMINAL_ENV: [&str; 4] = ["TERM_SESSION_ID", "ITERM_SESSION_ID", "LC_TERMINAL", "LC_TERMINAL_VERSION"];

/// Makes a tab Quas's terminal for the programs in it (F1-2): never the
/// terminal Quas was started from, such as Terminal.app while developing it,
/// whose zsh would restore that terminal's session in every tab.
fn terminal_env(command: &mut CommandBuilder) {
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "Quas");
    command.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
    for name in INHERITED_TERMINAL_ENV {
        command.env_remove(name);
    }
    leave_out_npm(command);
}

/// Variables npm sets for the script it runs, besides its own `npm_*`.
const NPM_ENV: [&str; 4] = ["INIT_CWD", "NODE", "COLOR", "EDITOR"];

/// Leaves out of a tab what `npm run tauri dev` gave Quas (F1-10): npm's
/// variables, the `EDITOR=vi` that starts zsh in vi mode, and the
/// `node_modules/.bin` directories ahead in `PATH`. The tab's login shell
/// sets what the user's own configuration sets. Only when npm started Quas.
fn leave_out_npm(command: &mut CommandBuilder) {
    if command.get_env("npm_lifecycle_event").is_none() {
        return;
    }
    let npm: Vec<String> = command.iter_full_env_as_str().map(|(name, _)| name).filter(|name| name.starts_with("npm_")).map(str::to_owned).collect();
    for name in npm.iter().map(String::as_str).chain(NPM_ENV) {
        command.env_remove(name);
    }
    let path = command.get_env("PATH").and_then(|path| path.to_str()).map(str::to_owned);
    if let Some(path) = path {
        let kept: Vec<&str> = path.split(':').filter(|dir| !dir.ends_with("/node_modules/.bin") && !dir.contains("/@npmcli/run-script/")).collect();
        command.env("PATH", kept.join(":"));
    }
}

/// What a tab runs: the user's login shell, or an agent inside it.
///
/// Both run in a login shell, so they get the same PATH as a regular terminal
/// app even when Quas is launched from Finder or the Dock. An agent runs as
/// the shell's command, so the shell, and with it the tab, ends with the
/// agent.
fn tab_command(
    agent: Option<&Agent>,
    session: Option<&str>,
    cwd: Option<String>,
    tab: &str,
    hooks_socket: &std::path::Path,
    zsh: Option<&std::path::Path>,
) -> CommandBuilder {
    let mut command = match agent {
        None => {
            let mut command = CommandBuilder::new_default_prog();
            // A terminal's zsh reports its command lines (F24-5).
            if let (Some(dir), Some(shell)) = (zsh, std::env::var_os("SHELL")) {
                zsh::apply(&mut command, &shell.to_string_lossy(), dir);
            }
            command
        }
        Some(agent) => {
            let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/zsh".into());
            let mut command = CommandBuilder::new(shell);
            // Interactive as well, so aliases and tools set up in the shell's
            // startup files are there too.
            // A session with a conversation is resumed, else started with
            // the id Quas chose; hooks come with the command (F22).
            let session = session.and_then(|id| agent.session(id));
            let hooks = if agent.reports_status { hook_settings() } else { None };
            command.args(["-l", "-i", "-c", &agent.script(session, hooks.as_deref())]);
            command
        }
    };
    if let Some(dir) = cwd.map(Into::into).or_else(|| std::env::var_os("HOME")) {
        command.cwd(dir);
    }
    // Agent hooks running in this terminal report to quasd, naming the
    // tab, which passes them on to the app (F43-9).
    command.env(hooks::TERMINAL_ENV, tab);
    command.env(hooks::SOCKET_ENV, hooks_socket);
    // Quas's status line runs the user's own after it (F51-2).
    if let Some(next) = hooks::user_status_line() {
        command.env(hooks::STATUS_LINE_NEXT_ENV, next);
    }
    terminal_env(&mut command);
    if std::env::var_os("LANG").is_none() {
        // Apps launched from Finder have no locale; without one, shells and
        // programs mishandle multibyte text such as Korean.
        command.env("LANG", "en_US.UTF-8");
    }
    command
}

/// What is kept of the window across restarts (F42).
const WINDOW_STATE: tauri_plugin_window_state::StateFlags = tauri_plugin_window_state::StateFlags::SIZE
    .union(tauri_plugin_window_state::StateFlags::POSITION)
    .union(tauri_plugin_window_state::StateFlags::MAXIMIZED)
    .union(tauri_plugin_window_state::StateFlags::FULLSCREEN);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // The window comes back where it was, as big as it was (F42).
        .plugin(
            // The window's place is restored in setup, not as the window is
            // made: zooming it as the plugin does is animated (F42-4).
            tauri_plugin_window_state::Builder::default().with_state_flags(WINDOW_STATE).skip_initial_state("main").build(),
        )
        .manage(Terminals::default())
        .menu(menu::build)
        .manage(Quit::default())
        .manage(aide::Aide::default())
        .manage(Browsing::default())
        .on_menu_event(|app, event| {
            let id = event.id().0.as_str();
            if id == menu::QUIT {
                request_quit(app);
            } else if id == menu::SETTINGS {
                open_settings(app);
            } else if settings_focused(app) {
                // With Settings in front only the UI's size, which both
                // windows follow, reaches the main window (F52-5).
                if id.starts_with("ui-") {
                    let _ = app.emit_to("main", "menu", id);
                }
            } else {
                let _ = app.emit_to("main", "menu", id);
            }
        })
        .on_window_event(|window, event| {
            // Kept as it changes, not only when Quas quits, which a restart
            // by tauri dev never lets it do (F42-1).
            if matches!(event, tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_)) {
                use tauri_plugin_window_state::AppHandleExt;
                let _ = window.app_handle().save_window_state(WINDOW_STATE);
            }
            // Closing the main window quits Quas, so it asks as Quit does;
            // closing Settings closes only Settings (F52-4).
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
                && !window.app_handle().state::<Quit>().confirmed.load(Ordering::SeqCst)
            {
                api.prevent_close();
                request_quit(window.app_handle());
            }
        })
        .setup(|app| {
            // Claude's usage limits, asked every few minutes (F51-5).
            usage::start(app.handle());
            // quasd for these workspaces, started when none runs (F43).
            let root = Workspaces::from_env().map(|workspaces| workspaces.root().to_path_buf()).unwrap_or_default();
            let hooks_app = app.handle().clone();
            let on_hook = move |line: String| {
                let Ok(message) = serde_json::from_str::<hooks::HookMessage>(&line) else { return };
                // Claude's usage goes straight to the page, kept for no tab (F51-1).
                if message.event == hooks::USAGE_EVENT {
                    if let Some(limits) = message.text.as_deref().and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok()) {
                        let _ = hooks_app.emit("claude-usage", limits);
                    }
                    return;
                }
                let (id, message) = hooks_app.state::<Terminals>().report(message);
                agent::emit(&hooks_app, id, message);
            };
            app.manage(quasd::Quasd::connect(daemon::socket_path(&std::env::temp_dir(), &root), on_hook));

            // Written at every start, so they follow the app's version.
            let zsh = app.path().app_data_dir().ok().map(|dir| dir.join("shell").join("zsh"));
            app.manage(ZshIntegration(zsh.filter(|dir| zsh::write(dir).is_ok())));
            // Terminals follow dragged edges at the display's full rate (F27-5).
            for window in app.webview_windows().values() {
                refresh_rate::allow_full_rate(window);
                // A development build says which checkout it runs (D1-1).
                #[cfg(debug_assertions)]
                let _ = window.set_title(&dev::title(&app.package_info().name));
                // Made hidden, so it shows only now, at its kept place and
                // size, without the system's animation (F42-4).
                restore_place(window);
                appears_at_once(window);
                let _ = window.show();
            }
            Ok(())
        })
        // A page that (re)loads shows its tabs anew: let go of its
        // terminals, whose programs run on in quasd for the tabs to show
        // again (F43-3).
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started {
                let terminals = webview.state::<Terminals>();
                let left: Vec<(u32, Terminal)> = terminals.sessions.lock().unwrap().drain().collect();
                for (id, terminal) in left {
                    terminals.detach(id, Some(terminal));
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            settings_open,
            settings_available,
            notice::notice_show,
            aide::history_keep,
            aide::history_page,
            terminal_open,
            terminal_write,
            terminal_resize,
            terminal_ack,
            terminal_close,
            terminal_detach,
            terminal_keep,
            terminal_kept,
            terminal_forget,
            terminal_prune,
            quit_jobs,
            open_in_finder,
            open_link,
            drop_paths,
            dev_checkouts,
            dev_run_as_quas,
            clipboard_write,
            clipboard_read,
            quit_cancel,
            quit_confirm,
            quit_restarting,
            workspaces_list,
            agents_list,
            input_source::input_source_current,
            input_source::input_source_english,
            input_source::input_source_select,
            directory_list,
            directory_holds_repository,
            branch_problem,
            repo_branches,
            workspace_create,
            workspace_add,
            workspace_uncommitted,
            workspace_remove,
            workspace_remove_repos,
            workspace_name_problem,
            repo_statuses,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            match event {
                tauri::RunEvent::ExitRequested { code: None, api, .. } if !quit_confirmed(app) => {
                    api.prevent_exit();
                    request_quit(app);
                }
                // The delegate is set by now: quitting from the Dock asks too (F43-7).
                tauri::RunEvent::Ready => {
                    system_quit::install(app);
                    // Once the menu bar is in place, as macOS adds AutoFill to it (F14-7).
                    menu::without_autofill();
                }
                _ => {}
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn opens_only_web_and_mail_links() {
        assert!(super::is_web_link("https://github.com/gyuwon/quas/pull/1"));
        assert!(super::is_web_link("HTTP://example.com"));
        assert!(super::is_web_link("mailto:someone@example.com"));
        assert!(!super::is_web_link("file:///etc/passwd"));
        assert!(!super::is_web_link("/Applications/Calculator.app"));
        assert!(!super::is_web_link("vscode://file/etc/passwd"));
    }

    use super::*;

    fn hook(tab: &str) -> hooks::HookMessage {
        hooks::HookMessage { terminal: tab.into(), event: "Stop".into(), session: Some(format!("session-{tab}")), detail: None, text: None }
    }

    fn showing(terminals: &Terminals, id: u32, tab: &str) -> std::os::unix::net::UnixStream {
        let (ours, theirs) = std::os::unix::net::UnixStream::pair().unwrap();
        terminals.sessions.lock().unwrap().insert(id, Terminal { key: tab.into(), terminal: quasd::Terminal::on_stream(tab, ours) });
        theirs
    }

    #[test]
    fn a_hook_goes_to_the_terminal_showing_its_tab() {
        let terminals = Terminals::default();
        let _quasd = showing(&terminals, 7, "tab-a");
        let (id, message) = terminals.route_hook(hook("tab-a")).expect("shown here");
        assert_eq!((id, message.session.as_deref()), (7, Some("session-tab-a")));
        assert!(terminals.pending_hooks.lock().unwrap().is_empty());
    }

    #[test]
    fn a_hook_for_a_tab_not_shown_yet_waits_for_it() {
        let terminals = Terminals::default();
        let _quasd = showing(&terminals, 7, "tab-a");
        assert!(terminals.route_hook(hook("tab-b")).is_none());
        let pending = terminals.pending_hooks.lock().unwrap().remove("tab-b").expect("kept");
        assert_eq!(pending.session.as_deref(), Some("session-tab-b"));
    }

    #[test]
    fn a_report_of_a_tab_not_shown_still_goes_to_the_page() {
        let terminals = Terminals::default();
        let _quasd = showing(&terminals, 7, "tab-a");
        let (id, message) = terminals.report(hook("tab-b"));
        assert_eq!(id, None);
        assert_eq!(message.terminal, "tab-b");
        // Kept too, for the session its tab follows once opened (F49-4).
        assert!(terminals.pending_hooks.lock().unwrap().contains_key("tab-b"));
        let (id, _) = terminals.report(hook("tab-a"));
        assert_eq!(id, Some(7));
    }

    #[test]
    fn a_terminal_let_go_of_keeps_its_id_for_its_tab() {
        let terminals = Terminals::default();
        let _quasd = showing(&terminals, 7, "tab-a");
        let terminal = terminals.sessions.lock().unwrap().remove(&7);
        terminals.detach(7, terminal);
        assert_eq!(terminals.detached.lock().unwrap().get("tab-a"), Some(&7));
    }

    #[test]
    fn a_tab_gets_nothing_of_the_npm_that_started_quas() {
        let mut command = CommandBuilder::new("/bin/sh");
        command.env("npm_lifecycle_event", "tauri");
        command.env("npm_config_cache", "/Users/me/.npm");
        command.env("INIT_CWD", "/Users/me/quas");
        command.env("NODE", "/usr/local/bin/node");
        command.env("COLOR", "0");
        command.env("EDITOR", "vi");
        command.env(
            "PATH",
            "/Users/me/quas/node_modules/.bin:/Users/me/node_modules/.bin:/node_modules/.bin:/lib/node_modules/npm/node_modules/@npmcli/run-script/lib/node-gyp-bin:/opt/homebrew/bin:/usr/bin",
        );
        terminal_env(&mut command);
        for name in ["npm_lifecycle_event", "npm_config_cache", "INIT_CWD", "NODE", "COLOR", "EDITOR"] {
            assert!(command.get_env(name).is_none(), "{name} is left");
        }
        assert_eq!(command.get_env("PATH").unwrap(), "/opt/homebrew/bin:/usr/bin");
    }

    #[test]
    fn a_tab_keeps_what_a_quas_npm_did_not_start_has() {
        let mut command = CommandBuilder::new("/bin/sh");
        // Whatever started these tests.
        command.env_remove("npm_lifecycle_event");
        command.env("EDITOR", "vi");
        command.env("COLOR", "0");
        command.env("PATH", "/Users/me/project/node_modules/.bin:/usr/bin");
        terminal_env(&mut command);
        assert_eq!(command.get_env("EDITOR").unwrap(), "vi");
        assert_eq!(command.get_env("COLOR").unwrap(), "0");
        assert_eq!(command.get_env("PATH").unwrap(), "/Users/me/project/node_modules/.bin:/usr/bin");
    }

    #[test]
    fn a_tab_is_quas_s_terminal_not_the_one_quas_started_from() {
        let mut command = CommandBuilder::new("/bin/sh");
        command.env("TERM_PROGRAM", "Apple_Terminal");
        command.env("TERM_SESSION_ID", "EAFCF77F");
        terminal_env(&mut command);
        assert_eq!(command.get_env("TERM_PROGRAM").unwrap(), "Quas");
        assert_eq!(command.get_env("TERM_PROGRAM_VERSION").unwrap(), env!("CARGO_PKG_VERSION"));
        assert_eq!(command.get_env("TERM").unwrap(), "xterm-256color");
        assert!(command.get_env("TERM_SESSION_ID").is_none());
    }
}
