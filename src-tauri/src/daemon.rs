//! quasd, the daemon that owns the terminals, so the programs in them
//! outlive a restart of the app (F43, docs/decisions/0016-a-daemon-owns-the-terminals.md).
//! It runs as `quas-app daemon` and, like pty.rs, does without Tauri.
//!
//! The app talks to it over a Unix socket in frames: a 4-byte big-endian
//! length, a tag byte, then the payload. A connection's first frame is a
//! [`Request`]:
//!
//! - `app`: the app's presence, with its protocol's version, answered with
//!   quasd's (F43-10). While one is connected, programs keep running; it
//!   may send `quit`, which ends every program.
//! - `open`: starts a program under a key, the tab's id (F20-9), and the
//!   connection becomes its terminal: output frames come, input frames go,
//!   with [`Control`] messages to resize, acknowledge and close.
//! - `attach`: the same for a program already running, after its recent
//!   output first.
//! - `list`: the keys of the programs running.
//!
//! Agent hooks of the programs it runs report to a second socket, beside
//! the first, as JSON lines naming the program's key; quasd passes each on
//! to the apps connected, as [`Event::Hook`], and keeps the last of each
//! program for an app that connects later (F43-9).
//!
//! The protocol only grows (F43-10): a side adds fields and message kinds,
//! which the other ignores when it does not know them, and never changes
//! or removes one. A change that cannot be made so raises [`PROTOCOL`],
//! which names a new socket.
//!
//! When the app goes away without quitting, programs keep running for
//! [`Limits::away`]; with no program and no app for [`Limits::idle`],
//! quasd ends.

use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::CommandBuilder;
use serde::{Deserialize, Serialize};

use crate::pty::{self, PtySession};

/// The protocol's major version, in the socket's name: raised only for a
/// change an older side would misread, so that an app starts a quasd of
/// its own beside the older one (F43-10).
pub const PROTOCOL: u32 = 1;

/// A frame holding a JSON message.
pub const JSON: u8 = 1;
/// A frame holding a program's output, from quasd to the app.
pub const OUTPUT: u8 = 2;
/// A frame holding input for a program, from the app to quasd.
pub const INPUT: u8 = 3;

/// How much of a program's recent output is kept for the next app to attach.
const KEPT_OUTPUT: usize = 2 * 1024 * 1024;
/// The largest frame either side accepts.
const MAX_FRAME: usize = 16 * 1024 * 1024;

/// The socket of the quasd for the workspaces in `root`, in `dir`: one per
/// protocol's version (F43-10) and per workspaces directory, so a sandbox's
/// Quas, with workspaces of its own, never ends the programs of another.
pub fn socket_path(dir: &Path, root: &Path) -> PathBuf {
    // FNV-1a: the same in every build, unlike std's hasher.
    let hash = root.as_os_str().as_encoded_bytes().iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    dir.join(format!("quasd-{PROTOCOL}-{:08x}.sock", hash as u32))
}

/// The socket agent hooks report to, beside quasd's `socket` (F43-9).
pub fn hooks_path(socket: &Path) -> PathBuf {
    socket.with_extension("hooks")
}

/// The log beside quasd's `socket` that F43-12 traces to.
pub fn log_path(socket: &Path) -> PathBuf {
    socket.with_extension("log")
}

/// Where trace() writes: set once, by the app or by quasd, and only with
/// `QUAS_DEBUG=1` (F43-12).
static TRACE: std::sync::OnceLock<Option<Mutex<std::fs::File>>> = std::sync::OnceLock::new();

/// Starts tracing to the log beside `socket`, when `QUAS_DEBUG=1`.
pub fn start_trace(socket: &Path) {
    TRACE.get_or_init(|| {
        if std::env::var("QUAS_DEBUG").as_deref() != Ok("1") {
            return None;
        }
        let file = std::fs::OpenOptions::new().create(true).append(true).open(log_path(socket)).ok()?;
        Some(Mutex::new(file))
    });
}

/// Writes `line()` to the log with the time and the process, when tracing.
pub fn trace(line: impl FnOnce() -> String) {
    if let Some(Some(file)) = TRACE.get() {
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        // One write per line: the app and quasd append to the same log.
        let line = format!("{}.{:03} {} {}\n", time.as_secs(), time.subsec_millis(), std::process::id(), line());
        let _ = file.lock().unwrap().write_all(line.as_bytes());
    }
}

/// How long quasd waits before ending programs, and itself.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// With no program and no app, quasd ends after this long.
    pub idle: Duration,
    /// After the app went away without quitting, programs end after this long (F43-8).
    pub away: Duration,
    /// How often quasd looks at both.
    pub tick: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self { idle: Duration::from_secs(10), away: Duration::from_secs(5 * 60), tick: Duration::from_millis(500) }
    }
}

/// A connection's first message.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum Request {
    /// `version`: the app's protocol's version (F43-10).
    App {
        #[serde(default)]
        version: u32,
    },
    /// `shown` is what the app drew above the program first, such as a
    /// tab's kept screen (F23): kept ahead of its output, so attaching again
    /// shows it too.
    Open {
        key: String,
        program: Program,
        cols: u16,
        rows: u16,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shown: Option<String>,
    },
    Attach { key: String, cols: u16, rows: u16 },
    List,
    /// What is kept of a program's output, in one frame, without taking it
    /// from the app showing it: for tracing a tab by hand (F43-12).
    Peek { key: String },
}

/// A program to run, as the app made it ready: quasd starts it as the app
/// would have, with the app's environment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Program {
    /// Empty for the user's login shell.
    pub argv: Vec<String>,
    pub cwd: Option<String>,
    pub env: Vec<(String, String)>,
}

impl From<&CommandBuilder> for Program {
    fn from(command: &CommandBuilder) -> Self {
        let text = |value: &std::ffi::OsString| value.to_string_lossy().into_owned();
        Self {
            argv: if command.is_default_prog() { Vec::new() } else { command.get_argv().iter().map(text).collect() },
            cwd: command.get_cwd().map(text),
            env: command.iter_full_env_as_str().map(|(key, value)| (key.to_string(), value.to_string())).collect(),
        }
    }
}

impl Program {
    pub fn command(&self) -> CommandBuilder {
        let mut command = if self.argv.is_empty() {
            CommandBuilder::new_default_prog()
        } else {
            CommandBuilder::from_argv(self.argv.iter().map(Into::into).collect())
        };
        command.env_clear();
        for (key, value) in &self.env {
            command.env(key, value);
        }
        if let Some(cwd) = &self.cwd {
            command.cwd(cwd);
        }
        command
    }
}

/// What the app sends on its `app` connection.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum AppMessage {
    /// Quas quits: every program ends (F43-6).
    Quit,
}

/// What the app sends on a terminal besides its input.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum Control {
    Resize { cols: u16, rows: u16 },
    /// The app has shown this many more bytes of output.
    Ack { bytes: usize },
    /// The tab closes: its program ends (F7-8).
    Close,
}

/// What quasd sends an app on its own, besides replies.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub enum Event {
    /// A line an agent hook wrote, naming its program's key as `terminal`.
    Hook { line: String },
}

/// quasd's answer to a request.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Reply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
    /// The program's process, for an open or attached terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    /// quasd's protocol's version, answering an app (F43-10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
}

/// Sent on a terminal when its program ends, after all its output.
#[derive(Debug, Serialize, Deserialize)]
pub struct Exit {
    pub exit_code: Option<u32>,
}

pub fn write_frame(writer: &mut impl Write, tag: u8, payload: &[u8]) -> io::Result<()> {
    let length = u32::try_from(payload.len() + 1).map_err(|_| io::Error::other("frame too large"))?;
    writer.write_all(&length.to_be_bytes())?;
    writer.write_all(&[tag])?;
    writer.write_all(payload)?;
    writer.flush()
}

pub fn write_json(writer: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    write_frame(writer, JSON, &serde_json::to_vec(message)?)
}

pub fn read_frame(reader: &mut impl Read) -> io::Result<(u8, Vec<u8>)> {
    let mut length = [0u8; 4];
    reader.read_exact(&mut length)?;
    let length = u32::from_be_bytes(length) as usize;
    if length == 0 || length > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "bad frame length"));
    }
    let mut frame = vec![0u8; length];
    reader.read_exact(&mut frame)?;
    let payload = frame.split_off(1);
    Ok((frame[0], payload))
}

pub fn read_json<T: for<'de> Deserialize<'de>>(reader: &mut impl Read) -> io::Result<T> {
    match read_frame(reader)? {
        (JSON, payload) => serde_json::from_slice(&payload).map_err(io::Error::other),
        _ => Err(io::Error::new(io::ErrorKind::InvalidData, "expected a message")),
    }
}

/// Serves on the socket at `path` until there is nothing left to serve.
/// Returns at once when another quasd already answers there.
pub fn run(path: &Path, limits: Limits) -> io::Result<()> {
    if UnixStream::connect(path).is_ok() {
        return Ok(());
    }
    start_trace(path);
    trace(|| format!("quasd serves {}", path.display()));
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    // Which file is this quasd's, to remove it as it ends unless another
    // quasd made the path its own since.
    let ours = std::fs::metadata(path)?.ino();
    let daemon = Arc::new(Daemon::default());
    let hooks = hooks_path(path);
    let _ = std::fs::remove_file(&hooks);
    let hook_listener = UnixListener::bind(&hooks)?;
    std::fs::set_permissions(&hooks, std::fs::Permissions::from_mode(0o600))?;
    let relaying = Arc::clone(&daemon);
    // One hook at a time, in the order they came, so the last one kept for
    // a program is the last it reported.
    thread::spawn(move || {
        for stream in hook_listener.incoming().flatten() {
            relaying.relay_hooks(stream);
        }
    });
    let serving = Arc::clone(&daemon);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let daemon = Arc::clone(&serving);
            thread::spawn(move || daemon.serve(stream));
        }
    });
    daemon.supervise(limits);
    // Our own listener still answers there, so the file says whose it is.
    if std::fs::metadata(path).is_ok_and(|metadata| metadata.ino() == ours) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(&hooks);
    }
    Ok(())
}

#[derive(Default)]
struct Daemon {
    terminals: Mutex<HashMap<String, Arc<Terminal>>>,
    /// Connected apps, and since when none is, while programs run.
    presence: Mutex<Presence>,
    next_attachment: AtomicU64,
}

#[derive(Default)]
struct Presence {
    /// Each connected app's connection, to send it events on.
    apps: Vec<(u64, Arc<Mutex<UnixStream>>)>,
    away_since: Option<Instant>,
    /// The last hook line of each program, for an app connecting later.
    last_hooks: HashMap<String, String>,
}

/// A program and what is kept of its output.
struct Terminal {
    session: Mutex<Option<PtySession>>,
    output: Arc<Output>,
}

impl Terminal {
    fn pid(&self) -> Option<u32> {
        self.session.lock().unwrap().as_ref().and_then(PtySession::pid)
    }
}

#[derive(Default)]
struct Output {
    /// The app showing the output, if any. Locked before `kept`.
    attached: Mutex<Option<Attachment>>,
    kept: Mutex<VecDeque<u8>>,
    /// Set as the program ends, before it is let go of.
    ended: std::sync::atomic::AtomicBool,
    /// How the program ended, once it has, for an app that attaches after.
    /// Locked after `attached`.
    exit: Mutex<Option<Option<u32>>>,
}

struct Attachment {
    id: u64,
    sender: Sender<Out>,
    stream: UnixStream,
}

enum Out {
    Data(Vec<u8>),
    Exit(Option<u32>),
}

impl Output {
    fn delivered(&self, bytes: &[u8]) {
        let mut attached = self.attached.lock().unwrap();
        {
            let mut kept = self.kept.lock().unwrap();
            kept.extend(bytes);
            let excess = kept.len().saturating_sub(KEPT_OUTPUT);
            kept.drain(..excess);
        }
        if let Some(attachment) = attached.as_ref()
            && attachment.sender.send(Out::Data(bytes.to_vec())).is_err()
        {
            *attached = None;
        }
    }

    fn exited(&self, code: Option<u32>) {
        let attached = self.attached.lock().unwrap();
        *self.exit.lock().unwrap() = Some(code);
        if let Some(attachment) = attached.as_ref() {
            let _ = attachment.sender.send(Out::Exit(code));
        }
    }

    /// Shows the output on `attachment` from here on, after what is kept
    /// from `kept_from` on, and the program's end if it came first: nothing
    /// the program wrote before the app attached is lost, however soon it
    /// wrote it. Returns the attachment it replaces.
    fn attach(&self, attachment: Attachment, kept_from: usize) -> Option<Attachment> {
        let mut attached = self.attached.lock().unwrap();
        let kept = self.kept.lock().unwrap();
        if kept_from < kept.len() {
            let _ = attachment
                .sender
                .send(Out::Data(kept.iter().skip(kept_from).copied().collect()));
        }
        drop(kept);
        if let Some(code) = *self.exit.lock().unwrap() {
            let _ = attachment.sender.send(Out::Exit(code));
        }
        attached.replace(attachment)
    }
}

impl Daemon {
    fn serve(self: Arc<Self>, mut stream: UnixStream) {
        let Ok(request) = read_json::<Request>(&mut stream) else { return };
        match request {
            Request::App { .. } => self.serve_app(stream),
            Request::List => {
                let mut keys: Vec<String> = self.terminals.lock().unwrap().keys().cloned().collect();
                keys.sort();
                let _ = write_json(&mut stream, &Reply { ok: true, keys, ..Reply::default() });
            }
            Request::Peek { key } => {
                let terminal = self.terminals.lock().unwrap().get(&key).cloned();
                match terminal {
                    Some(terminal) => {
                        let kept: Vec<u8> = terminal.output.kept.lock().unwrap().iter().copied().collect();
                        if write_json(&mut stream, &Reply { ok: true, pid: terminal.pid(), ..Reply::default() }).is_ok() {
                            let _ = write_frame(&mut stream, OUTPUT, &kept);
                        }
                    }
                    None => {
                        let _ = write_json(&mut stream, &Reply { error: Some("gone".into()), ..Reply::default() });
                    }
                }
            }
            Request::Open {
                key,
                program,
                cols,
                rows,
                shown,
            } => {
                // The app drew this itself; what the program wrote after is
                // the app's to see.
                let drawn = shown.as_ref().map_or(0, String::len);
                match self.open(&key, program.command(), cols, rows, shown) {
                    Ok(terminal) => {
                        if write_json(
                            &mut stream,
                            &Reply {
                                ok: true,
                                pid: terminal.pid(),
                                ..Reply::default()
                            },
                        )
                        .is_ok()
                        {
                            self.serve_terminal(&key, &terminal, stream, drawn, None);
                        }
                    }
                    Err(error) => {
                        let _ = write_json(
                            &mut stream,
                            &Reply {
                                error: Some(error),
                                ..Reply::default()
                            },
                        );
                    }
                }
            }
            Request::Attach { key, cols, rows } => {
                let terminal = self.terminals.lock().unwrap().get(&key).cloned();
                match terminal {
                    Some(terminal) => {
                        if write_json(
                            &mut stream,
                            &Reply {
                                ok: true,
                                pid: terminal.pid(),
                                ..Reply::default()
                            },
                        )
                        .is_ok()
                        {
                            self.serve_terminal(&key, &terminal, stream, 0, Some((cols, rows)));
                        }
                    }
                    None => {
                        let _ = write_json(&mut stream, &Reply { error: Some("gone".into()), ..Reply::default() });
                    }
                }
            }
        }
    }

    /// The app's presence: programs keep running while it is connected, and
    /// for a while after it goes without quitting.
    fn serve_app(&self, mut stream: UnixStream) {
        let id = self.next_attachment.fetch_add(1, Ordering::Relaxed);
        let Ok(writer) = stream.try_clone() else { return };
        let writer = Arc::new(Mutex::new(writer));
        {
            // Replied to and told what agents reported meanwhile before any
            // new hook reaches it, so it misses none.
            let mut presence = self.presence.lock().unwrap();
            let mut connection = writer.lock().unwrap();
            let _ = write_json(&mut *connection, &Reply { ok: true, version: Some(PROTOCOL), ..Reply::default() });
            for line in presence.last_hooks.values() {
                let _ = write_json(&mut *connection, &Event::Hook { line: line.clone() });
            }
            drop(connection);
            presence.apps.push((id, Arc::clone(&writer)));
            presence.away_since = None;
        }
        while let Ok(message) = read_json::<AppMessage>(&mut stream) {
            match message {
                AppMessage::Quit => {
                    self.end_all();
                    let _ = write_json(&mut *writer.lock().unwrap(), &Reply { ok: true, ..Reply::default() });
                }
            }
        }
        let mut presence = self.presence.lock().unwrap();
        presence.apps.retain(|(app, _)| *app != id);
        if presence.apps.is_empty() {
            presence.away_since = Some(Instant::now());
        }
    }

    /// Passes each line an agent hook writes on to the apps, keeping the
    /// last of each program (F43-9).
    fn relay_hooks(&self, stream: UnixStream) {
        use std::io::BufRead;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        for line in io::BufReader::new(stream).lines() {
            let Ok(line) = line else { break };
            let Some(key) = serde_json::from_str::<serde_json::Value>(&line)
                .ok()
                .and_then(|message| message.get("terminal")?.as_str().map(str::to_string))
            else {
                continue;
            };
            let mut presence = self.presence.lock().unwrap();
            trace(|| format!("{key}: hook to {} app(s): {line}", presence.apps.len()));
            for (_, app) in &presence.apps {
                let _ = write_json(&mut *app.lock().unwrap(), &Event::Hook { line: line.clone() });
            }
            presence.last_hooks.insert(key, line);
        }
    }

    fn open(
        self: &Arc<Self>,
        key: &str,
        command: CommandBuilder,
        cols: u16,
        rows: u16,
        shown: Option<String>,
    ) -> Result<Arc<Terminal>, String> {
        if self.terminals.lock().unwrap().contains_key(key) {
            return Err(format!("{key} runs already"));
        }
        let output = Arc::new(Output::default());
        if let Some(shown) = shown {
            output.kept.lock().unwrap().extend(shown.as_bytes());
        }
        let data = Arc::clone(&output);
        let ending = Arc::clone(&output);
        let daemon = Arc::clone(self);
        let ended_key = key.to_string();
        let session = PtySession::spawn(
            command,
            pty::size(cols, rows),
            move |bytes| data.delivered(bytes),
            move |code| {
                trace(|| format!("{ended_key}: ended, code {code:?}"));
                ending.ended.store(true, Ordering::SeqCst);
                ending.exited(code);
                daemon.terminals.lock().unwrap().remove(&ended_key);
                daemon.presence.lock().unwrap().last_hooks.remove(&ended_key);
            },
        )?;
        trace(|| format!("{key}: started, process {:?}", session.pid()));
        let terminal = Arc::new(Terminal { session: Mutex::new(Some(session)), output });
        let mut terminals = self.terminals.lock().unwrap();
        // A program that ended before it was listed is not listed at all.
        if !terminal.output.ended.load(Ordering::SeqCst) {
            terminals.insert(key.to_string(), Arc::clone(&terminal));
        }
        Ok(terminal)
    }

    /// Shows `terminal` on `stream` until the app lets go of it or another
    /// attaches. Attaching again sends the kept output first, then the size,
    /// changed and back, so a full-screen program draws itself anew (F43-5).
    fn serve_terminal(
        &self,
        key: &str,
        terminal: &Terminal,
        stream: UnixStream,
        kept_from: usize,
        attach: Option<(u16, u16)>,
    ) {
        let (sender, receiver) = mpsc::channel::<Out>();
        let Ok(mut writer) = stream.try_clone() else { return };
        let shown = key.to_string();
        thread::spawn(move || {
            for out in receiver {
                let written = match out {
                    Out::Data(bytes) => {
                        trace(|| format!("{shown}: {} bytes to the app", bytes.len()));
                        write_frame(&mut writer, OUTPUT, &bytes)
                    }
                    Out::Exit(exit_code) => {
                        trace(|| format!("{shown}: its end to the app, code {exit_code:?}"));
                        let _ = write_json(&mut writer, &Exit { exit_code });
                        break;
                    }
                };
                if written.is_err() {
                    break;
                }
            }
        });
        let id = self.next_attachment.fetch_add(1, Ordering::Relaxed);
        trace(|| format!("{key}: shown, {}, kept from byte {kept_from}", if attach.is_some() { "again" } else { "as it starts" }));
        let Ok(own) = stream.try_clone() else { return };
        if let Some(previous) = terminal.output.attach(
            Attachment {
                id,
                sender,
                stream: own,
            },
            kept_from,
        ) {
            let _ = previous.stream.shutdown(Shutdown::Both);
        }
        if let Some(session) = terminal.session.lock().unwrap().as_ref() {
            session.pace(true);
            if let Some((cols, rows)) = attach {
                let _ = session.resize(pty::size(cols, rows.saturating_sub(1).max(1)));
                let _ = session.resize(pty::size(cols, rows));
            }
        }
        let mut reader = stream;
        let mut close = false;
        while let Ok((tag, payload)) = read_frame(&mut reader) {
            let mut session = terminal.session.lock().unwrap();
            let Some(session) = session.as_mut() else { break };
            match tag {
                INPUT => {
                    let _ = session.write(&payload);
                }
                JSON => match serde_json::from_slice::<Control>(&payload) {
                    Ok(Control::Resize { cols, rows }) => {
                        let _ = session.resize(pty::size(cols, rows));
                    }
                    Ok(Control::Ack { bytes }) => session.acknowledge(bytes),
                    Ok(Control::Close) => {
                        close = true;
                        break;
                    }
                    Err(_) => {}
                },
                _ => {}
            }
        }
        if close {
            trace(|| format!("{key}: closed by its tab"));
            self.terminals.lock().unwrap().remove(key);
            terminal.session.lock().unwrap().take();
            return;
        }
        trace(|| format!("{key}: let go of by the app"));
        // Let go, unless another app attached since.
        let mut attached = terminal.output.attached.lock().unwrap();
        if attached.as_ref().is_some_and(|attachment| attachment.id == id) {
            *attached = None;
            drop(attached);
            if let Some(session) = terminal.session.lock().unwrap().as_ref() {
                session.pace(false);
            }
        }
    }

    /// Ends every program (F43-6, F43-8).
    fn end_all(&self) {
        let terminals: Vec<Arc<Terminal>> = self.terminals.lock().unwrap().drain().map(|(_, terminal)| terminal).collect();
        for terminal in terminals {
            terminal.session.lock().unwrap().take();
        }
    }

    /// Ends programs once the app is away for too long, and returns once
    /// there is neither a program nor an app for long enough.
    fn supervise(&self, limits: Limits) {
        let mut idle_since = Some(Instant::now());
        loop {
            thread::sleep(limits.tick);
            let (apps, away_since) = {
                let presence = self.presence.lock().unwrap();
                (presence.apps.len(), presence.away_since)
            };
            let programs = self.terminals.lock().unwrap().len();
            // Programs opened with no app ever connected count as away too.
            if apps == 0 && programs > 0 && away_since.is_none() {
                self.presence.lock().unwrap().away_since = Some(Instant::now());
            }
            if apps == 0 && away_since.is_some_and(|since| since.elapsed() >= limits.away) {
                self.end_all();
            }
            if apps > 0 || programs > 0 {
                idle_since = None;
            } else if idle_since.get_or_insert_with(Instant::now).elapsed() >= limits.idle {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver;

    const TIMEOUT: Duration = Duration::from_secs(10);

    fn limits() -> Limits {
        Limits { idle: Duration::from_millis(400), away: Duration::from_millis(800), tick: Duration::from_millis(50) }
    }

    /// A quasd serving in a directory of its own, and word when it returned.
    struct Quasd {
        dir: PathBuf,
        path: PathBuf,
        done: Receiver<()>,
    }

    impl Quasd {
        fn start(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("quasd-test-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let path = socket_path(&dir, Path::new("/workspaces"));
            let (sender, done) = mpsc::channel();
            let served = path.clone();
            thread::spawn(move || {
                run(&served, limits()).unwrap();
                let _ = sender.send(());
            });
            let deadline = Instant::now() + TIMEOUT;
            while UnixStream::connect(&path).is_err() {
                assert!(Instant::now() < deadline, "quasd did not start");
                thread::sleep(Duration::from_millis(10));
            }
            Self { dir, path, done }
        }

        fn request(&self, request: &Request) -> (UnixStream, Reply) {
            let mut stream = UnixStream::connect(&self.path).unwrap();
            stream.set_read_timeout(Some(TIMEOUT)).unwrap();
            write_json(&mut stream, request).unwrap();
            let reply = read_json(&mut stream).unwrap();
            (stream, reply)
        }

        /// The app's presence, kept while it lives.
        fn app(&self) -> UnixStream {
            let (stream, reply) = self.request(&Request::App { version: PROTOCOL });
            assert!(reply.ok);
            assert_eq!(reply.version, Some(PROTOCOL), "quasd says its version");
            stream
        }

        fn open(&self, key: &str, script: &str) -> UnixStream {
            let mut command = CommandBuilder::new("/bin/sh");
            command.args(["-c", script]);
            let request = Request::Open { key: key.into(), program: Program::from(&command), cols: 80, rows: 24, shown: None };
            let (stream, reply) = self.request(&request);
            assert!(reply.ok, "{:?}", reply.error);
            stream
        }

        fn attach(&self, key: &str) -> UnixStream {
            let (stream, reply) = self.request(&Request::Attach { key: key.into(), cols: 80, rows: 24 });
            assert!(reply.ok, "{:?}", reply.error);
            stream
        }

        fn returned_within(&self, time: Duration) -> bool {
            self.done.recv_timeout(time).is_ok()
        }
    }

    /// Leaves no program running after the test: quitting ends them all.
    impl Drop for Quasd {
        fn drop(&mut self) {
            if let Ok(mut app) = UnixStream::connect(&self.path) {
                let _ = app.set_read_timeout(Some(TIMEOUT));
                let _ = write_json(&mut app, &Request::App { version: PROTOCOL });
                let _ = read_json::<Reply>(&mut app);
                let _ = write_json(&mut app, &AppMessage::Quit);
                let _ = read_json::<Reply>(&mut app);
            }
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// Output until it holds `needle`; the shell's own echo is not mistaken
    /// for it when the script writes it split, as `re''ady`.
    fn read_until(stream: &mut UnixStream, needle: &str) -> String {
        let mut text = String::new();
        loop {
            match read_frame(stream).expect("output ended before the needle") {
                (OUTPUT, bytes) => text.push_str(&String::from_utf8_lossy(&bytes)),
                (JSON, payload) => panic!("program ended: {}", String::from_utf8_lossy(&payload)),
                _ => {}
            }
            if text.contains(needle) {
                return text;
            }
        }
    }

    fn pid_in(text: &str) -> i32 {
        let start = text.find("pid=").expect("no pid") + 4;
        text[start..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap()
    }

    fn gone_within(pid: i32, time: Duration) -> bool {
        let deadline = Instant::now() + time;
        // SAFETY: signal 0 only checks whether the process exists.
        while unsafe { libc::kill(pid, 0) } == 0 {
            if Instant::now() > deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(20));
        }
        true
    }

    fn attachment() -> (Attachment, Receiver<Out>) {
        let (sender, receiver) = mpsc::channel();
        let (stream, _) = UnixStream::pair().unwrap();
        (
            Attachment {
                id: 0,
                sender,
                stream,
            },
            receiver,
        )
    }

    #[test]
    fn the_app_that_opens_a_program_sees_what_it_wrote_before_it_attached() {
        let output = Output::default();
        output.kept.lock().unwrap().extend(b"drawn ");
        output.delivered(b"early");
        let (attachment, receiver) = attachment();
        output.attach(attachment, "drawn ".len());
        match receiver.try_recv() {
            Ok(Out::Data(bytes)) => assert_eq!(bytes, b"early"),
            _ => panic!("the early output is lost"),
        }
    }

    #[test]
    fn an_app_attaching_after_its_program_ended_hears_of_it() {
        let output = Output::default();
        output.exited(Some(3));
        let (attachment, receiver) = attachment();
        output.attach(attachment, 0);
        assert!(matches!(receiver.try_recv(), Ok(Out::Exit(Some(3)))));
    }

    #[test]
    fn runs_a_program_and_takes_its_input() {
        let quasd = Quasd::start("input");
        let _app = quasd.app();
        let mut terminal = quasd.open("a", "read line; echo got-$line; exec sleep 30");
        write_frame(&mut terminal, INPUT, b"hello\n").unwrap();
        read_until(&mut terminal, "got-hello");
    }

    #[test]
    fn attaching_again_shows_what_was_written_meanwhile() {
        let quasd = Quasd::start("attach");
        let _app = quasd.app();
        let mut terminal = quasd.open("a", "echo o''ne; sleep 0.5; echo t''wo; exec sleep 30");
        read_until(&mut terminal, "one");
        drop(terminal);
        thread::sleep(Duration::from_secs(1));
        let text = read_until(&mut quasd.attach("a"), "two");
        assert!(text.contains("one"), "{text:?}");
    }

    #[test]
    fn attaching_again_shows_what_the_app_drew_first() {
        let quasd = Quasd::start("shown");
        let _app = quasd.app();
        let mut command = CommandBuilder::new("/bin/sh");
        command.args(["-c", "echo t''wo; exec sleep 30"]);
        let open = Request::Open {
            key: "a".into(),
            program: Program::from(&command),
            cols: 80,
            rows: 24,
            shown: Some("kept screen\r\n".into()),
        };
        let (mut terminal, _) = quasd.request(&open);
        let text = read_until(&mut terminal, "two");
        assert!(!text.contains("kept screen"), "the app drew it already: {text:?}");
        drop(terminal);
        let again = read_until(&mut quasd.attach("a"), "two");
        assert!(again.starts_with("kept screen\r\n"), "{again:?}");
    }

    #[test]
    fn output_goes_on_while_no_app_shows_it() {
        let quasd = Quasd::start("unpaced");
        let _app = quasd.app();
        // About 400 KB, more than an app may leave unacknowledged.
        let terminal = quasd.open("a", "i=0; while [ $i -lt 40000 ]; do echo line$i; i=$((i+1)); done; echo fini''shed; exec sleep 30");
        drop(terminal);
        thread::sleep(Duration::from_secs(2));
        read_until(&mut quasd.attach("a"), "finished");
    }

    #[test]
    fn closing_a_terminal_ends_its_program() {
        let quasd = Quasd::start("close");
        let _app = quasd.app();
        let mut command = CommandBuilder::new("/bin/sh");
        command.args(["-c", "echo pid=$$ re''ady; exec sleep 30"]);
        let (mut terminal, reply) =
            quasd.request(&Request::Open { key: "a".into(), program: Program::from(&command), cols: 80, rows: 24, shown: None });
        let pid = pid_in(&read_until(&mut terminal, "ready"));
        assert_eq!(reply.pid, Some(pid as u32), "the reply names the program's process");
        write_json(&mut terminal, &Control::Close).unwrap();
        assert!(gone_within(pid, Duration::from_secs(5)));
    }

    #[test]
    fn a_program_that_ends_says_so() {
        let quasd = Quasd::start("exit");
        let _app = quasd.app();
        let mut terminal = quasd.open("a", "echo bye; exit 3");
        loop {
            if let (JSON, payload) = read_frame(&mut terminal).unwrap() {
                let exit: Exit = serde_json::from_slice(&payload).unwrap();
                assert_eq!(exit.exit_code, Some(3));
                break;
            }
        }
        let (_, reply) = quasd.request(&Request::List);
        assert!(reply.keys.is_empty());
    }

    #[test]
    fn quitting_ends_every_program_then_quasd() {
        let quasd = Quasd::start("quit");
        let mut app = quasd.app();
        let pids: Vec<i32> = ["a", "b"]
            .iter()
            .map(|key| pid_in(&read_until(&mut quasd.open(key, "echo pid=$$ re''ady; exec sleep 30"), "ready")))
            .collect();
        write_json(&mut app, &AppMessage::Quit).unwrap();
        assert!(read_json::<Reply>(&mut app).unwrap().ok);
        for pid in pids {
            assert!(gone_within(pid, Duration::from_secs(5)));
        }
        drop(app);
        assert!(quasd.returned_within(Duration::from_secs(3)));
    }

    #[test]
    fn programs_end_when_the_app_stays_away() {
        let quasd = Quasd::start("away");
        let app = quasd.app();
        let mut terminal = quasd.open("a", "echo pid=$$ re''ady; exec sleep 30");
        let pid = pid_in(&read_until(&mut terminal, "ready"));
        drop(terminal);
        drop(app);
        thread::sleep(Duration::from_millis(300));
        assert!(!gone_within(pid, Duration::ZERO), "ended before the app was away long enough");
        assert!(gone_within(pid, Duration::from_secs(5)));
        assert!(quasd.returned_within(Duration::from_secs(3)));
    }

    fn hook(quasd: &Quasd, line: &str) {
        let mut hooks = UnixStream::connect(hooks_path(&quasd.path)).unwrap();
        hooks.write_all(format!("{line}\n").as_bytes()).unwrap();
    }

    fn next_hook(app: &mut UnixStream) -> String {
        loop {
            if let (JSON, payload) = read_frame(app).unwrap()
                && let Ok(Event::Hook { line }) = serde_json::from_slice(&payload)
            {
                return line;
            }
        }
    }

    #[test]
    fn passes_agent_hooks_on_to_the_app() {
        let quasd = Quasd::start("hooks");
        let mut app = quasd.app();
        let line = r#"{"terminal":"a","event":"Stop","session":"s1"}"#;
        hook(&quasd, line);
        assert_eq!(next_hook(&mut app), line);
    }

    #[test]
    fn an_app_connecting_later_gets_the_last_hook_of_each_program() {
        let quasd = Quasd::start("hooks-later");
        let app = quasd.app();
        drop(app);
        hook(&quasd, r#"{"terminal":"a","event":"UserPromptSubmit","session":"s1"}"#);
        hook(&quasd, r#"{"terminal":"a","event":"Stop","session":"s2"}"#);
        thread::sleep(Duration::from_millis(200));
        let mut again = quasd.app();
        assert_eq!(next_hook(&mut again), r#"{"terminal":"a","event":"Stop","session":"s2"}"#);
    }

    #[test]
    fn quasd_ending_removes_its_sockets() {
        let quasd = Quasd::start("removes");
        drop(quasd.app());
        assert!(quasd.returned_within(Duration::from_secs(3)));
        assert!(!quasd.path.exists(), "its socket is left behind");
        assert!(!hooks_path(&quasd.path).exists(), "its hook socket is left behind");
    }

    #[test]
    fn quasd_stays_while_an_app_is_connected() {
        let quasd = Quasd::start("stays");
        let app = quasd.app();
        assert!(!quasd.returned_within(Duration::from_millis(1200)));
        drop(app);
        assert!(quasd.returned_within(Duration::from_secs(3)));
    }

    #[test]
    fn peeking_shows_what_is_kept_and_leaves_the_app_attached() {
        let quasd = Quasd::start("peek");
        let _app = quasd.app();
        let mut terminal = quasd.open("a", "echo o''ne; read line; echo t''wo; exec sleep 30");
        read_until(&mut terminal, "one");
        let (mut peek, reply) = quasd.request(&Request::Peek { key: "a".into() });
        assert!(reply.ok, "{:?}", reply.error);
        let (tag, kept) = read_frame(&mut peek).unwrap();
        assert_eq!(tag, OUTPUT);
        assert!(String::from_utf8_lossy(&kept).contains("one"));
        assert!(read_frame(&mut peek).is_err(), "a peek ends after what is kept");
        write_frame(&mut terminal, INPUT, b"\n").unwrap();
        read_until(&mut terminal, "two");
    }

    #[test]
    fn attaching_to_a_program_gone_is_refused() {
        let quasd = Quasd::start("gone");
        let _app = quasd.app();
        let (_, reply) = quasd.request(&Request::Attach { key: "nope".into(), cols: 80, rows: 24 });
        assert!(!reply.ok);
        assert_eq!(reply.error.as_deref(), Some("gone"));
    }

    #[test]
    fn lists_the_programs_running() {
        let quasd = Quasd::start("list");
        let _app = quasd.app();
        let _a = quasd.open("a", "exec sleep 30");
        let _b = quasd.open("b", "exec sleep 30");
        let (_, reply) = quasd.request(&Request::List);
        assert_eq!(reply.keys, ["a", "b"]);
    }

    #[test]
    fn each_workspaces_directory_has_a_quasd_of_its_own() {
        let dir = Path::new("/tmp");
        let mine = socket_path(dir, Path::new("/Users/me/quas/workspaces"));
        assert_eq!(mine, socket_path(dir, Path::new("/Users/me/quas/workspaces")));
        assert_ne!(mine, socket_path(dir, Path::new("/Users/me/quas-sandbox/workspaces")));
        assert!(mine.to_string_lossy().starts_with(&format!("/tmp/quasd-{PROTOCOL}-")));
    }

    #[test]
    fn a_program_keeps_what_the_app_made_ready() {
        let mut shell = CommandBuilder::new_default_prog();
        shell.cwd("/tmp");
        shell.env("QUAS_TEST", "1");
        let program = Program::from(&shell);
        assert!(program.argv.is_empty());
        let again = program.command();
        assert!(again.is_default_prog());
        assert_eq!(again.get_cwd().unwrap(), "/tmp");
        assert_eq!(again.get_env("QUAS_TEST").unwrap(), "1");
        assert_eq!(Program::from(&again), program);

        let mut agent = CommandBuilder::new("/bin/zsh");
        agent.args(["-l", "-c", "claude"]);
        assert_eq!(Program::from(&agent).command().get_argv(), agent.get_argv());
    }

    #[test]
    fn a_second_quasd_leaves_the_first_serving() {
        let quasd = Quasd::start("second");
        let _app = quasd.app();
        run(&quasd.path, limits()).unwrap();
        let (_, reply) = quasd.request(&Request::List);
        assert!(reply.ok);
    }
}
