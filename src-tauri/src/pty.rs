//! Pseudo-terminal sessions, independent of Tauri so they can be tested alone.

use std::io::{ErrorKind, Read, Write};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread;

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};

const READ_BUFFER_SIZE: usize = 64 * 1024;

/// How long programs get to end after their terminal hangs up, before
/// whatever still runs on it is killed (F7-8).
const HANGUP_GRACE: std::time::Duration = std::time::Duration::from_secs(2);

/// Held while a pseudo-terminal is opened (F7-9).
static OPENPTY: Mutex<()> = Mutex::new(());

/// Most output bytes delivered but not yet acknowledged by the consumer.
/// Once reached, reading pauses, the kernel buffer fills and the program
/// blocks on write, so a fast producer cannot flood a slow renderer.
pub const MAX_UNACKED_BYTES: usize = 256 * 1024;

#[derive(Default)]
struct FlowState {
    unacked: usize,
    closed: bool,
    /// Reading goes on without waiting for acknowledgements, as while no
    /// app shows the output and quasd only keeps it (F43, ADR 0016).
    unpaced: bool,
}

/// Backpressure between the reader thread and the consumer of its output.
#[derive(Default)]
struct Flow {
    state: Mutex<FlowState>,
    changed: Condvar,
}

impl Flow {
    /// Records delivered bytes and blocks while too many are unacknowledged.
    /// Returns false once the session is closed.
    fn delivered(&self, bytes: usize) -> bool {
        let mut state = self.state.lock().unwrap();
        state.unacked += bytes;
        while state.unacked >= MAX_UNACKED_BYTES && !state.closed && !state.unpaced {
            state = self.changed.wait(state).unwrap();
        }
        !state.closed
    }

    fn acknowledge(&self, bytes: usize) {
        let mut state = self.state.lock().unwrap();
        state.unacked = state.unacked.saturating_sub(bytes);
        self.changed.notify_all();
    }

    fn close(&self) {
        self.state.lock().unwrap().closed = true;
        self.changed.notify_all();
    }

    fn pace(&self, paced: bool) {
        let mut state = self.state.lock().unwrap();
        state.unpaced = !paced;
        // What was read meanwhile went to no consumer, which owes nothing for it.
        state.unacked = 0;
        self.changed.notify_all();
    }
}

/// A running program attached to a pseudo-terminal.
///
/// Output is delivered on a background thread through `on_data`. When the
/// program exits and all of its output has been read, `on_exit` is called
/// once with its exit code. The consumer must report rendered bytes with
/// [`PtySession::acknowledge`]; see [`MAX_UNACKED_BYTES`]. Dropping the session
/// kills the program.
pub struct PtySession {
    flow: Arc<Flow>,
    master: Box<dyn MasterPty + Send>,
    /// Input for the writer thread, so writing never blocks the caller even
    /// when the program is not reading.
    input: mpsc::Sender<Vec<u8>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    /// The program started, such as the shell of a terminal tab.
    pid: Option<u32>,
}

/// What a terminal's shell is doing (F24).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Foreground {
    /// The shell's working directory.
    pub cwd: Option<std::path::PathBuf>,
    /// The process group leader of the foreground job, when it is not the
    /// shell itself waiting at its prompt.
    pub job: Option<i32>,
}

impl PtySession {
    pub fn spawn<D, E>(
        command: CommandBuilder,
        size: PtySize,
        mut on_data: D,
        on_exit: E,
    ) -> Result<Self, String>
    where
        D: FnMut(&[u8]) + Send + 'static,
        E: FnOnce(Option<u32>) + Send + 'static,
    {
        let pair = open_pty(size)?;
        let mut child = pair.slave.spawn_command(command).map_err(to_string)?;
        // Keep no slave handle open here, so reads reach end of file once the
        // program and its descendants close the terminal.
        drop(pair.slave);

        let killer = child.clone_killer();
        let pid = child.process_id();
        let mut reader = pair.master.try_clone_reader().map_err(to_string)?;
        let mut writer = pair.master.take_writer().map_err(to_string)?;
        let (input, inputs) = mpsc::channel::<Vec<u8>>();
        thread::spawn(move || {
            for data in inputs {
                if writer.write_all(&data).and_then(|()| writer.flush()).is_err() {
                    break;
                }
            }
        });

        let flow = Arc::new(Flow::default());
        let reader_flow = Arc::clone(&flow);
        let waiter = thread::spawn(move || child.wait().ok().map(|status| status.exit_code()));
        thread::spawn(move || {
            let mut buffer = vec![0u8; READ_BUFFER_SIZE];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(n) => {
                        on_data(&buffer[..n]);
                        if !reader_flow.delivered(n) {
                            break;
                        }
                    }
                    Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            // Let go of the terminal before waiting for the program: a program
            // ending closes its side of the terminal, which waits until what
            // it wrote is read, so holding it here would keep both waiting
            // for good (F7-8).
            drop(reader);
            // Report the exit only after all output has been delivered.
            on_exit(waiter.join().ok().flatten());
        });

        Ok(Self {
            flow,
            master: pair.master,
            input,
            killer,
            pid,
        })
    }

    /// The program's working directory and the foreground job, when one
    /// runs in place of the program, such as a command a shell started.
    /// The app reads them from the program's process instead (quasd.rs).
    #[cfg(test)]
    pub fn foreground(&self) -> Foreground {
        let Some(pid) = self.pid.and_then(|pid| i32::try_from(pid).ok()) else {
            return Foreground::default();
        };
        let leader = self.master.process_group_leader();
        Foreground {
            cwd: crate::process::cwd(pid),
            job: leader.filter(|&leader| leader != pid && leader > 0),
        }
    }

    /// Queues `data` for the program and returns at once.
    pub fn write(&mut self, data: &[u8]) -> Result<(), String> {
        self.input.send(data.to_vec()).map_err(to_string)
    }

    pub fn resize(&self, size: PtySize) -> Result<(), String> {
        self.master.resize(size).map_err(to_string)
    }

    /// The program's process.
    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    /// Reports that the consumer has handled `bytes` of delivered output.
    pub fn acknowledge(&self, bytes: usize) {
        self.flow.acknowledge(bytes);
    }

    /// Whether reading waits for the consumer's acknowledgements, as it does
    /// from the start. Unpaced, the program never stops for want of one, as
    /// while no app shows its output (F43). Pacing again starts counting anew.
    pub fn pace(&self, paced: bool) {
        self.flow.pace(paced);
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        self.flow.close();
        // What runs on the terminal, listed before the hangup: once the shell
        // ends, the system detaches the terminal from what it leaves behind,
        // which then can no longer be found by it (F7-8).
        let tty = self.master.tty_name();
        let running = tty.as_deref().map(crate::process::on_tty).unwrap_or_default();
        // A job an interactive shell runs, such as an agent, is in a process
        // group of its own. The shell and the kernel hang it up when the
        // shell goes; hang it up directly too, not relying on either.
        let pid = self.pid.and_then(|pid| i32::try_from(pid).ok());
        let job = self.master.process_group_leader().filter(|&leader| Some(leader) != pid && leader > 0);
        if let Some(job) = job {
            // SAFETY: kill only sends a signal to the job's process group.
            unsafe { libc::kill(-job, libc::SIGHUP) };
        }
        let _ = self.killer.kill();
        // Some programs ignore the hangup, as Claude Code does, and keep
        // running: kill what was on the terminal, as listed at the hangup,
        // once it had time to end, with the process groups they were in, so
        // a child started since, such as a tool an agent was starting, goes
        // too. Never the group Quas itself is in.
        // SAFETY: getpgid and getpgrp only read process groups.
        let own = unsafe { libc::getpgrp() };
        let mut groups: Vec<i32> = running.iter().map(|&pid| unsafe { libc::getpgid(pid) }).filter(|&group| group > 0 && group != own).collect();
        groups.sort_unstable();
        groups.dedup();
        // A copy of the terminal's descriptor is held until then, so the
        // terminal cannot be reused by a new tab in the meantime.
        let (false, Ok(held)) = (running.is_empty(), self.master.try_clone_reader()) else { return };
        thread::spawn(move || {
            thread::sleep(HANGUP_GRACE);
            for group in groups {
                // SAFETY: kill only sends a signal to a group that was on this terminal.
                unsafe { libc::kill(-group, libc::SIGKILL) };
            }
            for pid in running {
                // SAFETY: kill only sends a signal to a process that was on this terminal.
                unsafe { libc::kill(pid, libc::SIGKILL) };
            }
            drop(held);
        });
    }
}

/// Opens a pseudo-terminal. macOS's openpty fails now and then, with errno
/// -6, when threads call it at once, as tabs opening together do; one at a
/// time it does not (F7-9).
fn open_pty(size: PtySize) -> Result<portable_pty::PtyPair, String> {
    let _one_at_a_time = OPENPTY.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    native_pty_system().openpty(size).map_err(to_string)
}

pub fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn to_string(error: impl ToString) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{self, Receiver};
    use std::time::{Duration, Instant};

    const TIMEOUT: Duration = Duration::from_secs(10);

    enum Event {
        Data(Vec<u8>),
        Exit(Option<u32>),
    }

    fn spawn(program: &str, args: &[&str]) -> (PtySession, Receiver<Event>) {
        let mut command = CommandBuilder::new(program);
        command.args(args);
        let (sender, receiver) = mpsc::channel();
        let data_sender = sender.clone();
        let session = PtySession::spawn(
            command,
            size(80, 24),
            move |bytes| {
                let _ = data_sender.send(Event::Data(bytes.to_vec()));
            },
            move |code| {
                let _ = sender.send(Event::Exit(code));
            },
        )
        .expect("spawn should succeed");
        (session, receiver)
    }

    /// Collects output until it contains `needle`.
    fn read_until(receiver: &Receiver<Event>, needle: &str) -> String {
        let deadline = Instant::now() + TIMEOUT;
        let mut output = String::new();
        while !output.contains(needle) {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match receiver.recv_timeout(remaining) {
                Ok(Event::Data(bytes)) => output.push_str(&String::from_utf8_lossy(&bytes)),
                Ok(Event::Exit(code)) => panic!("exited with {code:?} before {needle:?}: {output:?}"),
                Err(_) => panic!("timed out waiting for {needle:?}: {output:?}"),
            }
        }
        output
    }

    /// Collects output until the program exits, returning both.
    fn read_to_exit(receiver: &Receiver<Event>) -> (String, Option<u32>) {
        let mut output = String::new();
        loop {
            match receiver.recv_timeout(TIMEOUT) {
                Ok(Event::Data(bytes)) => output.push_str(&String::from_utf8_lossy(&bytes)),
                Ok(Event::Exit(code)) => return (output, code),
                Err(_) => panic!("timed out waiting for exit: {output:?}"),
            }
        }
    }

    #[test]
    fn delivers_output_then_exit_code() {
        let (_session, receiver) = spawn("/bin/sh", &["-c", "printf hello; exit 3"]);
        let (output, code) = read_to_exit(&receiver);
        assert!(output.contains("hello"), "output: {output:?}");
        assert_eq!(code, Some(3));
    }

    #[test]
    fn written_input_reaches_the_program() {
        let (mut session, receiver) = spawn("/bin/cat", &[]);
        session.write("안녕 quas\n".as_bytes()).unwrap();
        read_until(&receiver, "안녕 quas");
    }

    #[test]
    fn the_foreground_is_the_job_a_shell_runs() {
        let (mut session, receiver) = spawn("/bin/zsh", &["-f", "-i"]);
        let dir = std::env::temp_dir().canonicalize().unwrap();
        // Quoted apart, so the echo of the typed line does not match.
        session.write(format!("cd '{}' && echo re''ady\n", dir.display()).as_bytes()).unwrap();
        read_until(&receiver, "\nready");
        let idle = session.foreground();
        assert_eq!(idle.cwd.map(|cwd| cwd.canonicalize().unwrap()), Some(dir));
        assert_eq!(idle.job, None);
        session.write(b"sleep 30\n").unwrap();
        let deadline = Instant::now() + TIMEOUT;
        let job = loop {
            if let Some(job) = session.foreground().job {
                break job;
            }
            assert!(Instant::now() < deadline, "no foreground job");
            thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(crate::process::offered_command(job).as_deref(), Some("sleep 30"));
    }

    #[test]
    fn dropping_the_session_hangs_up_the_job_it_runs() {
        let (mut session, receiver) = spawn("/bin/zsh", &["-f", "-i"]);
        session.write(b"echo re''ady; sleep 30\n").unwrap();
        read_until(&receiver, "\nready");
        let deadline = Instant::now() + TIMEOUT;
        let job = loop {
            if let Some(job) = session.foreground().job {
                break job;
            }
            assert!(Instant::now() < deadline, "no foreground job");
            thread::sleep(Duration::from_millis(20));
        };
        drop(session);
        // SAFETY: signal 0 only checks whether the process exists.
        let alive = || unsafe { libc::kill(job, 0) } == 0;
        while alive() {
            assert!(Instant::now() < deadline, "the job outlived its terminal");
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn dropping_the_session_kills_a_job_that_ignores_the_hangup() {
        // The shell ends on the hangup; the job it runs ignores it, as
        // Claude Code does.
        let (mut session, receiver) = spawn("/bin/zsh", &["-f", "-i"]);
        session.write(b"sh -c \"trap '' HUP; echo re''ady; sleep 30\"\n").unwrap();
        read_until(&receiver, "\nready");
        let deadline = Instant::now() + TIMEOUT;
        let job = loop {
            if let Some(job) = session.foreground().job {
                break job;
            }
            assert!(Instant::now() < deadline, "no foreground job");
            thread::sleep(Duration::from_millis(20));
        };
        drop(session);
        // SAFETY: signal 0 only checks whether the process exists.
        // Its whole group, the sleep it started included.
        let alive = || unsafe { libc::kill(-job, 0) } == 0;
        let deadline = Instant::now() + HANGUP_GRACE + TIMEOUT;
        while alive() {
            assert!(Instant::now() < deadline, "the program outlived its terminal");
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn dropping_the_session_ends_a_job_still_writing() {
        // On the hangup the job starts writing more than the terminal holds,
        // which nothing reads any more, and ignores the hangup itself: it
        // ends only when killed.
        let (mut session, receiver) = spawn("/bin/zsh", &["-f", "-i"]);
        session
            .write(b"sh -c \"trap 'yes | head -c 1000000' HUP; echo re''ady; sleep 30\"\n")
            .unwrap();
        read_until(&receiver, "\nready");
        let deadline = Instant::now() + TIMEOUT;
        let job = loop {
            if let Some(job) = session.foreground().job {
                break job;
            }
            assert!(Instant::now() < deadline, "no foreground job");
            thread::sleep(Duration::from_millis(20));
        };
        drop(session);
        // SAFETY: signal 0 only checks whether the process exists; one stuck
        // ending still does.
        // Its whole group, the writers it started included.
        let alive = || unsafe { libc::kill(-job, 0) } == 0;
        let deadline = Instant::now() + HANGUP_GRACE + TIMEOUT;
        while alive() {
            assert!(Instant::now() < deadline, "the job never ended");
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn writing_returns_while_the_program_does_not_read() {
        let (mut session, _receiver) = spawn("/bin/sh", &["-c", "stty raw; sleep 60"]);
        std::thread::sleep(Duration::from_millis(300));
        let started = Instant::now();
        session.write(&[b'x'; 64 * 1024]).unwrap();
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn terminals_opened_at_once_all_open() {
        // Unlocked, about one in a thousand of these failed (F7-9).
        let threads: Vec<_> = (0..32)
            .map(|_| {
                thread::spawn(|| {
                    for _ in 0..50 {
                        open_pty(size(80, 24)).expect("a terminal should open");
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
    }

    #[test]
    fn resize_changes_the_terminal_size() {
        let (mut session, receiver) = spawn("/bin/sh", &[]);
        session.resize(size(120, 40)).unwrap();
        session.write(b"stty size\n").unwrap();
        read_until(&receiver, "40 120");
    }

    /// Sums output bytes that arrive within `window`.
    fn bytes_within(receiver: &Receiver<Event>, window: Duration) -> usize {
        let deadline = Instant::now() + window;
        let mut total = 0;
        while let Ok(Event::Data(bytes)) =
            receiver.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            total += bytes.len();
        }
        total
    }

    #[test]
    fn output_pauses_until_acknowledged() {
        let (session, receiver) = spawn("/usr/bin/yes", &[]);
        let first = bytes_within(&receiver, Duration::from_millis(500));
        assert!(first >= MAX_UNACKED_BYTES, "delivered only {first} bytes");
        assert!(first < MAX_UNACKED_BYTES + READ_BUFFER_SIZE, "delivered {first} bytes without acknowledgement");
        assert_eq!(bytes_within(&receiver, Duration::from_millis(300)), 0);

        session.acknowledge(first);
        assert!(bytes_within(&receiver, Duration::from_millis(500)) > 0);
    }

    #[test]
    fn unpaced_output_goes_on_without_acknowledgements() {
        let (session, receiver) = spawn("/usr/bin/yes", &[]);
        assert!(bytes_within(&receiver, Duration::from_millis(500)) < MAX_UNACKED_BYTES + READ_BUFFER_SIZE);
        session.pace(false);
        assert!(bytes_within(&receiver, Duration::from_millis(500)) > 2 * MAX_UNACKED_BYTES, "paused while unpaced");

        session.pace(true);
        bytes_within(&receiver, Duration::from_millis(500));
        assert_eq!(bytes_within(&receiver, Duration::from_millis(300)), 0, "read on without acknowledgements");
    }

    #[test]
    fn dropping_a_paused_session_ends_the_program() {
        let (session, receiver) = spawn("/usr/bin/yes", &[]);
        bytes_within(&receiver, Duration::from_millis(500));
        drop(session);
        let (_, code) = read_to_exit(&receiver);
        assert_ne!(code, Some(0));
    }

    #[test]
    fn dropping_the_session_ends_the_program() {
        let (session, receiver) = spawn("/bin/sleep", &["60"]);
        drop(session);
        let (_, code) = read_to_exit(&receiver);
        assert_ne!(code, Some(0));
    }
}
