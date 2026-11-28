//! The app's side of quasd (F43, docs/decisions/0016-a-daemon-owns-the-terminals.md):
//! starting it, staying connected to it as its app, and showing its
//! terminals. The app runs no terminal itself: when quasd cannot be had, a
//! tab says why, and the next tab to open tries again (F43-1).

use std::io;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::CommandBuilder;

use crate::daemon::{self, AppMessage, Control, Event, Exit, Program, Reply, Request};
use crate::pty::Foreground;

/// How long quasd may take to start and to answer.
const WAIT: Duration = Duration::from_secs(5);

/// The app's connection to quasd, or none when it could not be had. One
/// value, shared by cloning, so the app keeps it as Tauri state of this one
/// type and finds it under no other.
#[derive(Clone)]
pub struct Quasd(Arc<Connection>);

struct Connection {
    socket: PathBuf,
    /// The app's connection, made again when quasd went away.
    app: Mutex<Option<UnixStream>>,
    on_hook: Arc<dyn Fn(String) + Send + Sync>,
    /// What runs as quasd: this executable, but for tests.
    executable: PathBuf,
}

impl Quasd {
    /// Connects to the quasd at `socket` as its app, starting it from this
    /// executable when none answers. Lines agent hooks report through it
    /// go to `on_hook` (F43-9).
    pub fn connect(socket: PathBuf, on_hook: impl Fn(String) + Send + Sync + 'static) -> Self {
        let executable = std::env::current_exe().unwrap_or_default();
        daemon::start_trace(&socket);
        let quasd = Self(Arc::new(Connection { socket, app: Mutex::new(None), on_hook: Arc::new(on_hook), executable }));
        if let Err(error) = quasd.ensure() {
            eprintln!("quasd: {error}");
        }
        quasd
    }

    /// Makes sure the app is connected, starting quasd anew when it went
    /// away, such as after a crash.
    fn ensure(&self) -> io::Result<()> {
        let mut app = self.0.app.lock().unwrap();
        if app.is_some() {
            return Ok(());
        }
        let stream = app_connection(&self.0.socket, &self.0.executable)?;
        let mut events = stream.try_clone()?;
        let quasd = Arc::clone(&self.0);
        thread::spawn(move || {
            while let Ok((tag, payload)) = daemon::read_frame(&mut events) {
                if tag == daemon::JSON
                    && let Ok(Event::Hook { line }) = serde_json::from_slice(&payload)
                {
                    (quasd.on_hook)(line);
                }
            }
            // quasd went away: the next terminal to open connects anew.
            quasd.app.lock().unwrap().take();
        });
        *app = Some(stream);
        Ok(())
    }

    /// Where the hooks of the programs quasd runs report (F43-9).
    pub fn hooks_path(&self) -> PathBuf {
        daemon::hooks_path(&self.0.socket)
    }

    /// Ends every program, as Quas quits (F43-6).
    // Quitting sends it once it asks first (F43-6); tests end with it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn quit(&self) {
        if let Some(app) = self.0.app.lock().unwrap().as_mut() {
            daemon::trace(|| "the app quits: every program ends".into());
            let _ = daemon::write_json(app, &AppMessage::Quit);
        }
    }

    /// Shows the program running under `key` again, or else starts
    /// `command` under it, below `shown`, what the page drew first. Returns
    /// the terminal, and whether it was running.
    pub fn open(
        &self,
        key: &str,
        command: &CommandBuilder,
        cols: u16,
        rows: u16,
        shown: Option<String>,
    ) -> Result<(Terminal, bool), String> {
        self.ensure().map_err(|error| format!("could not start quasd: {error}"))?;
        let attach = Request::Attach { key: key.to_string(), cols, rows };
        let (stream, reply) = self.request(&attach).map_err(|error| error.to_string())?;
        if reply.ok {
            daemon::trace(|| format!("{key}: shown again by the app, process {:?}", reply.pid));
            return Ok((Terminal::new(key, stream, reply.pid), true));
        }
        let open = Request::Open { key: key.to_string(), program: Program::from(command), cols, rows, shown };
        let (stream, reply) = self.request(&open).map_err(|error| error.to_string())?;
        if !reply.ok {
            daemon::trace(|| format!("{key}: refused, {:?}", reply.error));
            return Err(reply.error.unwrap_or_else(|| "quasd refused".into()));
        }
        daemon::trace(|| format!("{key}: started by the app, process {:?}", reply.pid));
        Ok((Terminal::new(key, stream, reply.pid), false))
    }

    fn request(&self, request: &Request) -> io::Result<(UnixStream, Reply)> {
        let mut stream = UnixStream::connect(&self.0.socket)?;
        stream.set_read_timeout(Some(WAIT))?;
        daemon::write_json(&mut stream, request)?;
        let reply = daemon::read_json(&mut stream)?;
        // macOS refuses this once quasd has closed its side, as after a
        // refusal; a terminal it serves stays open.
        let _ = stream.set_read_timeout(None);
        Ok((stream, reply))
    }
}

fn app_connection(socket: &Path, executable: &Path) -> io::Result<UnixStream> {
    if UnixStream::connect(socket).is_err() {
        start(socket, executable)?;
    }
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(WAIT))?;
    daemon::write_json(
        &mut stream,
        &Request::App {
            version: daemon::PROTOCOL,
        },
    )?;
    let reply: Reply = daemon::read_json(&mut stream)?;
    if !reply.ok {
        return Err(io::Error::other("quasd refused the app"));
    }
    // A quasd of this socket speaks this major version; a later one may
    // know more, which it adds without changing what this app knows (F43-10).
    if let Some(version) = reply.version.filter(|&version| version != daemon::PROTOCOL) {
        eprintln!(
            "quasd speaks protocol {version}, this app {}",
            daemon::PROTOCOL
        );
    }
    stream.set_read_timeout(None)?;
    Ok(stream)
}

/// Starts quasd from this executable, in a session of its own so it
/// outlives the app, and waits until it answers.
fn start(socket: &Path, executable: &Path) -> io::Result<()> {
    let mut command = Command::new(executable);
    command
        .arg("daemon")
        .arg(socket)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: setsid is async-signal-safe, as pre_exec requires.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command.spawn()?;
    let deadline = Instant::now() + WAIT;
    while UnixStream::connect(socket).is_err() {
        if Instant::now() > deadline {
            return Err(io::Error::other("quasd did not start"));
        }
        thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

/// A terminal quasd runs, as the app shows it.
pub struct Terminal {
    /// The tab's id it runs under, for the log (F43-12).
    key: String,
    writer: Mutex<UnixStream>,
    pid: Option<u32>,
    /// Set when the app lets go of it, so the end of the connection is no
    /// end of the program.
    detached: Arc<AtomicBool>,
}

impl Terminal {
    fn new(key: &str, stream: UnixStream, pid: Option<u32>) -> Self {
        Self { key: key.to_string(), writer: Mutex::new(stream), pid, detached: Arc::new(AtomicBool::new(false)) }
    }

    /// A terminal on `stream`, as quasd would serve it, for the app's tests.
    #[cfg(test)]
    pub fn on_stream(key: &str, stream: UnixStream) -> Self {
        Self::new(key, stream, None)
    }

    /// Delivers the program's output to `on_data` on a thread of its own,
    /// then its end to `on_exit`, as PtySession does. A quasd gone counts
    /// as the program's end.
    pub fn listen<D, E>(&self, mut on_data: D, on_exit: E) -> Result<(), String>
    where
        D: FnMut(&[u8]) + Send + 'static,
        E: FnOnce(Option<u32>) + Send + 'static,
    {
        let mut reader = self.writer.lock().unwrap().try_clone().map_err(|error| error.to_string())?;
        let detached = Arc::clone(&self.detached);
        let key = self.key.clone();
        thread::spawn(move || {
            loop {
                match daemon::read_frame(&mut reader) {
                    Ok((daemon::OUTPUT, bytes)) => {
                        daemon::trace(|| format!("{key}: {} bytes to the page", bytes.len()));
                        on_data(&bytes)
                    }
                    Ok((daemon::JSON, payload)) => {
                        if let Ok(exit) = serde_json::from_slice::<Exit>(&payload) {
                            daemon::trace(|| format!("{key}: its end to the page, code {:?}", exit.exit_code));
                            return on_exit(exit.exit_code);
                        }
                    }
                    Ok(_) => {}
                    Err(_) => {
                        let detached = detached.load(Ordering::SeqCst);
                        daemon::trace(|| format!("{key}: connection ended, {}", if detached { "let go" } else { "as an end" }));
                        if !detached {
                            on_exit(None);
                        }
                        return;
                    }
                }
            }
        });
        Ok(())
    }

    pub fn write(&self, data: &[u8]) -> Result<(), String> {
        daemon::write_frame(&mut *self.writer.lock().unwrap(), daemon::INPUT, data).map_err(|error| error.to_string())
    }

    fn control(&self, control: &Control) -> Result<(), String> {
        daemon::write_json(&mut *self.writer.lock().unwrap(), control).map_err(|error| error.to_string())
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), String> {
        self.control(&Control::Resize { cols, rows })
    }

    pub fn acknowledge(&self, bytes: usize) {
        let _ = self.control(&Control::Ack { bytes });
    }

    /// Ends the program, as its tab closes.
    pub fn close(&self) {
        let _ = self.control(&Control::Close);
    }

    /// Lets go of the terminal, its program running on, as the page reloads (F43-3).
    pub fn detach(&self) {
        self.detached.store(true, Ordering::SeqCst);
        let _ = self.writer.lock().unwrap().shutdown(Shutdown::Both);
    }

    /// What the shell is doing, read from its process: quasd holds the terminal.
    pub fn foreground(&self) -> Foreground {
        let Some(pid) = self.pid.and_then(|pid| i32::try_from(pid).ok()) else {
            return Foreground::default();
        };
        Foreground {
            cwd: crate::process::cwd(pid),
            job: crate::process::terminal_group(pid).filter(|&group| group != pid),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    const TIMEOUT: Duration = Duration::from_secs(10);

    /// A quasd serving in a thread, as the app's own would in its process,
    /// and its directory, removed after the test.
    struct Served {
        socket: PathBuf,
        dir: PathBuf,
    }

    impl Drop for Served {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn serving(name: &str) -> Served {
        let dir = std::env::temp_dir().join(format!("qa-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let socket = daemon::socket_path(&dir, Path::new("/workspaces"));
        let served = socket.clone();
        let limits = daemon::Limits { idle: Duration::from_millis(400), away: Duration::from_secs(5), tick: Duration::from_millis(50) };
        thread::spawn(move || daemon::run(&served, limits).unwrap());
        let deadline = Instant::now() + TIMEOUT;
        while UnixStream::connect(&socket).is_err() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(10));
        }
        Served { socket, dir }
    }

    fn sh(script: &str) -> CommandBuilder {
        let mut command = CommandBuilder::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    fn listen(terminal: &Terminal) -> mpsc::Receiver<Option<Vec<u8>>> {
        let (sender, receiver) = mpsc::channel();
        let ended = sender.clone();
        terminal
            .listen(move |bytes| drop(sender.send(Some(bytes.to_vec()))), move |_| drop(ended.send(None)))
            .unwrap();
        receiver
    }

    fn read_until(receiver: &mpsc::Receiver<Option<Vec<u8>>>, needle: &str) -> String {
        let mut text = String::new();
        while !text.contains(needle) {
            match receiver.recv_timeout(TIMEOUT).expect("no output") {
                Some(bytes) => text.push_str(&String::from_utf8_lossy(&bytes)),
                None => panic!("ended before {needle:?}: {text:?}"),
            }
        }
        text
    }

    #[test]
    fn a_tab_shows_its_program_again_after_letting_go() {
        let served = serving("again");
        let quasd = Quasd::connect(served.socket.clone(), |_| {});
        let (terminal, running) = quasd
            .open(
                "tab",
                &sh("read line; echo got-$line; exec sleep 30"),
                80,
                24,
                None,
            )
            .unwrap();
        assert!(!running);
        let output = listen(&terminal);
        terminal.write(b"one\n").unwrap();
        read_until(&output, "got-one");
        terminal.detach();
        assert_eq!(output.recv_timeout(Duration::from_millis(300)), Err(mpsc::RecvTimeoutError::Disconnected));

        let (again, running) = quasd.open("tab", &sh("echo a new program"), 80, 24, None).unwrap();
        assert!(running, "the program was not running any more");
        let text = read_until(&listen(&again), "got-one");
        assert!(!text.contains("a new program"));
        quasd.quit();
    }

    #[test]
    fn closing_ends_the_program_and_says_so() {
        let served = serving("close");
        let quasd = Quasd::connect(served.socket.clone(), |_| {});
        let (terminal, _) = quasd.open("tab", &sh("echo re''ady; exec sleep 30"), 80, 24, None).unwrap();
        let output = listen(&terminal);
        read_until(&output, "ready");
        terminal.close();
        loop {
            if output.recv_timeout(TIMEOUT).unwrap().is_none() {
                break;
            }
        }
        let (_, running) = quasd.open("tab", &sh("exec sleep 30"), 80, 24, None).unwrap();
        assert!(!running);
        quasd.quit();
    }

    #[test]
    fn reads_what_the_shell_runs_from_its_process() {
        let served = serving("foreground");
        let quasd = Quasd::connect(served.socket.clone(), |_| {});
        let mut shell = CommandBuilder::new("/bin/zsh");
        shell.args(["-f", "-i"]);
        shell.cwd("/tmp");
        let (terminal, _) = quasd.open("tab", &shell, 80, 24, None).unwrap();
        let output = listen(&terminal);
        terminal.write(b"echo re''ady; sleep 30\n").unwrap();
        read_until(&output, "\nready");
        let deadline = Instant::now() + TIMEOUT;
        let foreground = loop {
            let foreground = terminal.foreground();
            if foreground.job.is_some() {
                break foreground;
            }
            assert!(Instant::now() < deadline, "no foreground job");
            thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(foreground.cwd.unwrap().canonicalize().unwrap(), Path::new("/tmp").canonicalize().unwrap());
        assert_eq!(crate::process::offered_command(foreground.job.unwrap()).as_deref(), Some("sleep 30"));
        quasd.quit();
    }

    #[test]
    fn hooks_reach_the_app_through_quasd() {
        let served = serving("hooks");
        let (sender, received) = mpsc::channel();
        let quasd = Quasd::connect(served.socket.clone(), move |line| drop(sender.send(line)));
        let mut hooks = UnixStream::connect(quasd.hooks_path()).unwrap();
        std::io::Write::write_all(&mut hooks, b"{\"terminal\":\"tab\",\"event\":\"Stop\"}\n").unwrap();
        assert_eq!(received.recv_timeout(TIMEOUT).unwrap(), r#"{"terminal":"tab","event":"Stop"}"#);
        quasd.quit();
    }

    #[test]
    fn a_tab_says_why_when_quasd_cannot_start() {
        // /usr/bin/true starts and ends, never answering as quasd.
        let socket = std::env::temp_dir().join(format!("qa-none-{}.sock", std::process::id()));
        let quasd = Quasd(Arc::new(Connection {
            socket,
            app: Mutex::new(None),
            on_hook: Arc::new(|_| {}),
            executable: PathBuf::from("/usr/bin/true"),
        }));
        let error = quasd.open("tab", &sh("true"), 80, 24, None).err().expect("no quasd, no terminal");
        assert!(error.contains("could not start quasd"), "{error}");
    }
}
