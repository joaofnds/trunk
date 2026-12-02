//! `trunk serve` as a test meets it: a harness that starts the built binary on a
//! machine of its own, and the viewer's end of the wire.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

/// Long enough that only a hang reaches it, on a machine running every suite at once,
/// and short of the runner's own limit, so a hang is reported with what was awaited.
pub const DEADLINE: Duration = Duration::from_mins(1);

const MARKER: &str = "__TRUNK_SERVE__";

/// A home directory and a review store no other test or program shares, and the
/// `trunk` processes that run under them.
pub struct ServeHarness {
    trunk: PathBuf,
    home: Arc<tempfile::TempDir>,
    data_dir: Option<Arc<tempfile::TempDir>>,
    login_shell: PathBuf,
}

impl ServeHarness {
    /// `trunk` is the built binary, which only a test crate can name:
    /// `env!("CARGO_BIN_EXE_trunk")`.
    pub fn setup(trunk: &str) -> Self {
        Self {
            trunk: PathBuf::from(trunk),
            home: Arc::new(tempfile::tempdir().unwrap()),
            data_dir: Some(Arc::new(tempfile::tempdir().unwrap())),
            login_shell: PathBuf::from("/bin/sh"),
        }
    }

    /// Leave the store where Trunk puts it under the home directory.
    pub fn with_the_store_under_home(mut self) -> Self {
        self.data_dir = None;
        self
    }

    /// Run `shell` where the server asks its user's login shell for the PATH.
    pub fn with_login_shell(mut self, shell: &Path) -> Self {
        self.login_shell = shell.to_path_buf();
        self
    }

    pub fn home(&self) -> &Path {
        self.home.path()
    }

    /// Start a server and read its first message.
    pub fn serve(&self) -> (Server, Viewer) {
        self.connect(self.trunk_command().arg("serve"))
    }

    /// Start a server behind a shell that writes `noise` first, as a login shell's
    /// startup file would.
    pub fn serve_after(&self, noise: &str) -> (Server, Viewer) {
        let mut shell = Command::new("/bin/sh");
        shell
            .args(["-c", r#"printf '%s' "$1"; exec "$0" serve"#])
            .arg(&self.trunk)
            .arg(noise);
        self.connect(self.on_this_machine(&mut shell))
    }

    /// Run `trunk` with `arguments` to its end.
    pub fn trunk(&self, arguments: &[&str]) -> Output {
        run_to_its_end(self.trunk_command().args(arguments))
    }

    /// Run `trunk review` with `arguments` to its end, from inside `repository`, as
    /// an agent on the server's machine does.
    pub fn trunk_review(&self, repository: &Path, arguments: &[&str]) -> Output {
        let mut command = self.trunk_command();
        run_to_its_end(
            command
                .current_dir(repository)
                .arg("review")
                .args(arguments),
        )
    }

    /// Start the server `command` runs and read its first message.
    fn connect(&self, command: &mut Command) -> (Server, Viewer) {
        let mut child = command
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("start trunk serve");
        let input = child.stdin.take().expect("the server's input is piped");
        let output = child.stdout.take().expect("the server's output is piped");
        let server = Server::watch(child, (self.home.clone(), self.data_dir.clone()));
        let viewer = Viewer::connect(input, output);

        (server, viewer)
    }

    fn trunk_command(&self) -> Command {
        let mut command = Command::new(&self.trunk);
        self.on_this_machine(&mut command);
        command
    }

    /// Give `command` this harness's home and store, no display, and none of the
    /// developer's shell or git configuration.
    fn on_this_machine<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command
            .env("HOME", self.home.path())
            .env("SHELL", &self.login_shell)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        for unset in [
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "XDG_DATA_HOME",
            "XDG_CONFIG_HOME",
            "GIT_EDITOR",
            "EDITOR",
            "VISUAL",
        ] {
            command.env_remove(unset);
        }
        match &self.data_dir {
            Some(data_dir) => command.env("TRUNK_DATA_DIR", data_dir.path()),
            None => command.env_remove("TRUNK_DATA_DIR"),
        }
    }
}

fn run_to_its_end(command: &mut Command) -> Output {
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start trunk");
    let pid = child.id();
    let (done, collected) = channel();
    std::thread::spawn(move || done.send(child.wait_with_output()));

    collected.recv_timeout(DEADLINE).map_or_else(
        |_| {
            end(pid, libc::SIGKILL);
            panic!("{command:?} did not exit");
        },
        |output| output.expect("collect trunk's output"),
    )
}

/// A login shell that says it has started and then never answers, as one does whose
/// startup files hang.
pub struct HungLoginShell {
    files: tempfile::TempDir,
    started: std::cell::Cell<Option<u32>>,
    /// The reading end of a pipe the shell holds open for as long as it runs.
    held_open: std::cell::RefCell<Option<std::fs::File>>,
}

impl HungLoginShell {
    pub fn install() -> Self {
        let files = tempfile::tempdir().unwrap();
        for fifo in ["started", "held-open", "never"] {
            let made = Command::new("mkfifo")
                .arg(files.path().join(fifo))
                .status()
                .unwrap();
            assert!(made.success(), "mkfifo failed");
        }
        let shell = Self {
            files,
            started: std::cell::Cell::new(None),
            held_open: std::cell::RefCell::new(None),
        };
        let script = format!(
            "#!/bin/sh\necho $$ > '{}'\nexec 3> '{}'\nread line < '{}'\n",
            shell.file("started").display(),
            shell.file("held-open").display(),
            shell.file("never").display()
        );
        std::fs::write(shell.path(), script).unwrap();
        std::fs::set_permissions(
            shell.path(),
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();

        shell
    }

    pub fn path(&self) -> PathBuf {
        self.file("shell")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.files.path().join(name)
    }

    pub fn wait_until_started(&self) {
        let pid = std::fs::read_to_string(self.file("started")).unwrap();
        self.started.set(Some(pid.trim().parse().unwrap()));
        let held_open = std::fs::File::open(self.file("held-open")).unwrap();
        self.held_open.replace(Some(held_open));
    }

    /// Wait until the shell that started has ended, which closes its end of the pipe.
    pub fn wait_until_gone(&self) {
        let mut held_open = self.held_open.take().expect("the shell has started");
        before_the_deadline("the login shell ends", move || {
            held_open.read_to_end(&mut Vec::new())
        })
        .unwrap();
    }
}

impl Drop for HungLoginShell {
    fn drop(&mut self) {
        if let Some(pid) = self.started.get() {
            signal_group(pid, libc::SIGKILL);
            end(pid, libc::SIGKILL);
        }
    }
}

fn end(pid: u32, signal: libc::c_int) {
    let pid = libc::pid_t::try_from(pid).expect("a process id fits pid_t");
    unsafe { libc::kill(pid, signal) };
}

/// A running `trunk serve` process, in a process group of its own, so that what it
/// started can be told from everything else on the machine.
pub struct Server {
    pid: u32,
    exits: Receiver<ExitStatus>,
    exited: Option<ExitStatus>,
    /// Its home and its store, which a server still running would create again
    /// were they removed under it.
    _directories: Directories,
}

type Directories = (Arc<tempfile::TempDir>, Option<Arc<tempfile::TempDir>>);

impl Server {
    fn watch(mut child: Child, directories: Directories) -> Self {
        let pid = child.id();
        let (exited, exits) = channel();
        std::thread::spawn(move || exited.send(child.wait().expect("wait for the server")));

        Self {
            pid,
            exits,
            exited: None,
            _directories: directories,
        }
    }

    pub fn terminate(&self) {
        end(self.pid, libc::SIGTERM);
    }

    /// Wait for the process to exit.
    pub fn exit(&mut self) -> ExitStatus {
        let status = self
            .exits
            .recv_timeout(DEADLINE)
            .expect("the server did not exit");
        self.exited = Some(status);
        status
    }

    /// Whether a process the server started is still running. Ask once the server
    /// has exited.
    pub fn left_a_process_running(&self) -> bool {
        signal_group(self.pid, 0)
    }

    fn exits_when_told_to_terminate(&self) -> bool {
        self.terminate();
        self.exits.recv_timeout(DEADLINE).is_ok()
    }
}

impl Drop for Server {
    /// A server killed while it is exiting leaves its coverage profile cut short,
    /// and one such profile fails the whole coverage run. So a server still running
    /// is told to terminate and left to exit before what it started is killed.
    fn drop(&mut self) {
        let hung = self.exited.is_none()
            && !std::thread::panicking()
            && !self.exits_when_told_to_terminate();
        signal_group(self.pid, libc::SIGKILL);

        assert!(
            !hung,
            "the server was told to terminate as its test ended and did not exit"
        );
    }
}

/// Send `signal` to every process in the group `leader` leads, and say whether there
/// was one to send it to. Signal 0 only asks.
fn signal_group(leader: u32, signal: libc::c_int) -> bool {
    let group = libc::pid_t::try_from(leader).expect("a process id fits pid_t");
    unsafe { libc::kill(-group, signal) == 0 }
}

/// What the server answered one request with.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    Ok(Value),
    Err(Value),
    Refused { code: String },
    Raw { mime: String, bytes: Vec<u8> },
}

/// One message from the server: its line, and the raw bytes the line names.
struct Message {
    line: Value,
    raw: Vec<u8>,
}

impl Message {
    fn answers(&self, id: u64) -> bool {
        self.line["id"].as_u64() == Some(id)
    }

    fn is_event(&self, name: &str) -> bool {
        self.line["event"].as_str() == Some(name)
    }

    fn into_answer(self) -> Answer {
        let Value::Object(mut line) = self.line else {
            panic!("a message that is no object: {}", self.line);
        };

        if let Some(value) = line.remove("ok") {
            Answer::Ok(value)
        } else if let Some(error) = line.remove("err") {
            Answer::Err(error)
        } else if let Some(refusal) = line.remove("refused") {
            let code = refusal["code"].as_str().expect("a refusal carries a code");
            Answer::Refused { code: code.into() }
        } else if line.contains_key("bytes") {
            let mime = line["mime"].as_str().expect("raw bytes carry a MIME type");
            Answer::Raw {
                mime: mime.into(),
                bytes: self.raw,
            }
        } else {
            panic!("a message that answers nothing: {line:?}");
        }
    }
}

/// The viewer's end of the wire: it writes requests, and reads everything after the
/// marker as messages.
pub struct Viewer {
    input: Option<Box<dyn Write + Send>>,
    messages: Receiver<Message>,
    passed_over: Vec<Message>,
    hello: Value,
    next_id: u64,
}

impl Viewer {
    /// Read up to the marker and the first message after it.
    pub fn connect(input: impl Write + Send + 'static, output: impl Read + Send + 'static) -> Self {
        let (read, messages) = channel();
        std::thread::spawn(move || read_messages(BufReader::new(output), &read));
        let mut viewer = Self {
            input: Some(Box::new(input)),
            messages,
            passed_over: Vec::new(),
            hello: Value::Null,
            next_id: 1,
        };
        viewer.hello = viewer.next_message().line;

        viewer
    }

    /// The first message the server wrote.
    pub const fn hello(&self) -> &Value {
        &self.hello
    }

    /// Send a command and return the id its answer will carry.
    pub fn send(&mut self, command: &str, arguments: Value) -> u64 {
        let id = self.take_id();
        self.write_line(&json!({ "id": id, "cmd": command, "args": arguments }).to_string());
        id
    }

    /// Ask for the bytes behind a `trunk-asset://` URL.
    pub fn send_asset(&mut self, url: &str) -> u64 {
        let id = self.take_id();
        self.write_line(&json!({ "id": id, "asset": url }).to_string());
        id
    }

    pub fn write_line(&mut self, line: &str) {
        self.write(format!("{line}\n").as_bytes());
    }

    pub fn write(&mut self, bytes: &[u8]) {
        let mut input = self.input.take().expect("the viewer's end is open");
        let bytes = bytes.to_vec();
        let written = before_the_deadline("the server takes what the viewer wrote", move || {
            input.write_all(&bytes).expect("write to the server");
            input.flush().expect("flush to the server");
            input
        });

        self.input = Some(written);
    }

    /// Close the viewer's end, which the server reads as the end of its input.
    pub fn close(&mut self) {
        self.input = None;
    }

    /// The answer to the request `id`, whatever arrives before it.
    pub fn answer(&mut self, id: u64) -> Answer {
        self.next_where(|message| message.answers(id)).into_answer()
    }

    /// Send a command and return what it answered, which must not be an error.
    pub fn call(&mut self, command: &str, arguments: Value) -> Value {
        let id = self.send(command, arguments);
        match self.answer(id) {
            Answer::Ok(value) => value,
            other => panic!("{command} answered {other:?}"),
        }
    }

    /// Send `command` until the server refuses it with `code`, which is how a viewer
    /// sees that the server has taken up something it was told from outside the
    /// stream, such as a signal.
    pub fn send_until_refused(&mut self, code: &str, command: &str, arguments: &Value) {
        let refused = Answer::Refused { code: code.into() };
        for _try in 0..10_000 {
            let id = self.send(command, arguments.clone());
            if self.answer(id) == refused {
                return;
            }
        }
        panic!("{command} was never refused as {code}");
    }

    /// The next refusal that names no request.
    pub fn refusal_without_id(&mut self) -> Answer {
        self.next_where(|message| {
            message.line.get("refused").is_some() && message.line.get("id").is_none()
        })
        .into_answer()
    }

    /// The payload of the next `name` event.
    pub fn event(&mut self, name: &str) -> Value {
        self.next_where(|message| message.is_event(name)).line["payload"].take()
    }

    /// Wait for the next `name` event that carries `payload`.
    pub fn event_carrying(&mut self, name: &str, payload: &Value) {
        self.next_where(|message| message.is_event(name) && message.line["payload"] == *payload);
    }

    /// Wait for the next beat.
    pub fn beat(&mut self) {
        self.next_where(|message| message.line.get("beat").is_some());
    }

    /// The next message not yet taken, as its line, or `None` once the server's
    /// output has ended.
    pub fn next(&mut self) -> Option<Value> {
        if !self.passed_over.is_empty() {
            return Some(self.passed_over.remove(0).line);
        }

        match self.messages.recv_timeout(DEADLINE) {
            Ok(message) => Some(message.line),
            Err(RecvTimeoutError::Disconnected) => None,
            Err(RecvTimeoutError::Timeout) => panic!("the server wrote nothing and did not end"),
        }
    }

    /// Every message not yet taken, as its line, up to the end of the server's output.
    pub fn rest(&mut self) -> Vec<Value> {
        let mut rest: Vec<Value> = self.passed_over.drain(..).map(|m| m.line).collect();
        loop {
            match self.messages.recv_timeout(DEADLINE) {
                Ok(message) => rest.push(message.line),
                Err(RecvTimeoutError::Disconnected) => return rest,
                Err(RecvTimeoutError::Timeout) => panic!("the server's output did not end"),
            }
        }
    }

    const fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn next_where(&mut self, wanted: impl Fn(&Message) -> bool) -> Message {
        if let Some(found) = self.passed_over.iter().position(&wanted) {
            return self.passed_over.remove(found);
        }

        loop {
            let message = self.next_message();
            if wanted(&message) {
                return message;
            }
            self.passed_over.push(message);
        }
    }

    fn next_message(&self) -> Message {
        match self.messages.recv_timeout(DEADLINE) {
            Ok(message) => message,
            Err(RecvTimeoutError::Disconnected) => panic!(
                "the server's output ended, after {:?}",
                self.passed_over.iter().map(|m| &m.line).collect::<Vec<_>>()
            ),
            Err(RecvTimeoutError::Timeout) => panic!("the server wrote nothing more"),
        }
    }
}

/// Discard everything up to the marker line, then pass on each message until the
/// output ends.
fn read_messages(mut output: impl BufRead, read: &Sender<Message>) {
    let mut line = String::new();
    loop {
        line.clear();
        if output.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        if line.trim_end_matches('\n') == MARKER {
            break;
        }
    }

    loop {
        line.clear();
        if output.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let line: Value = serde_json::from_str(&line)
            .unwrap_or_else(|error| panic!("a line that is not JSON ({error}): {line:?}"));
        let length = line["bytes"].as_u64().unwrap_or(0);
        let mut raw = vec![0; usize::try_from(length).expect("a length fits usize")];
        output.read_exact(&mut raw).expect("the raw bytes follow");
        if read.send(Message { line, raw }).is_err() {
            return;
        }
    }
}

/// What `wait` returns, or a panic naming `what` when it has not returned by the
/// deadline, so that a hang fails as what was awaited.
pub fn before_the_deadline<T: Send + 'static>(
    what: &str,
    wait: impl FnOnce() -> T + Send + 'static,
) -> T {
    let (done, waited) = channel();
    std::thread::spawn(move || done.send(wait()));

    waited
        .recv_timeout(DEADLINE)
        .unwrap_or_else(|_| panic!("waited a minute and it did not happen: {what}"))
}

/// One direction of an in-memory stream. A write returns once the reader has taken
/// the bytes, so a second write returning says the first was read in full.
pub fn pipe() -> (PipeWriter, PipeReader) {
    pipe_holding(0)
}

/// One direction of an in-memory stream that takes `writes` writes before a writer
/// has to wait for the reader.
pub fn pipe_holding(writes: usize) -> (PipeWriter, PipeReader) {
    let (written, reads) = sync_channel(writes);
    (
        PipeWriter(written),
        PipeReader {
            reads,
            unread: Vec::new(),
        },
    )
}

pub struct PipeWriter(SyncSender<Vec<u8>>);

impl Write for PipeWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0
            .send(bytes.to_vec())
            .map(|()| bytes.len())
            .map_err(|_| std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub struct PipeReader {
    reads: Receiver<Vec<u8>>,
    unread: Vec<u8>,
}

impl Read for PipeReader {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        if self.unread.is_empty() {
            match self.reads.recv() {
                Ok(written) => self.unread = written,
                Err(_) => return Ok(0),
            }
        }

        let taken = into.len().min(self.unread.len());
        into[..taken].copy_from_slice(&self.unread[..taken]);
        self.unread.drain(..taken);
        Ok(taken)
    }
}

/// The test's hold on a server's output: while it carries nothing, a write to it
/// waits, as one does on a link that has stopped carrying bytes without closing.
pub struct Link(Arc<Carrying>);

struct Carrying {
    state: Mutex<LinkState>,
    changed: Condvar,
}

struct LinkState {
    stopped: bool,
    writes_waiting: usize,
}

impl Link {
    /// Put the link in front of `onto`, carrying.
    pub fn onto<W: Write>(onto: W) -> (Carried<W>, Self) {
        let carrying = Arc::new(Carrying {
            state: Mutex::new(LinkState {
                stopped: false,
                writes_waiting: 0,
            }),
            changed: Condvar::new(),
        });
        let carried = Carried {
            carrying: Arc::clone(&carrying),
            onto,
        };

        (carried, Self(carrying))
    }

    pub fn stops_carrying(&self) {
        self.0.state.lock().unwrap().stopped = true;
    }

    pub fn carries_again(&self) {
        self.0.state.lock().unwrap().stopped = false;
        self.0.changed.notify_all();
    }

    /// Wait until the server is in a write the link is not carrying.
    pub fn until_a_write_waits(&self) {
        let nothing_written = self
            .0
            .changed
            .wait_timeout_while(self.0.state.lock().unwrap(), DEADLINE, |state| {
                state.writes_waiting == 0
            })
            .unwrap()
            .1
            .timed_out();

        assert!(!nothing_written, "the server wrote nothing to the link");
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.carries_again();
    }
}

pub struct Carried<W> {
    carrying: Arc<Carrying>,
    onto: W,
}

impl<W: Write> Write for Carried<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut state = self.carrying.state.lock().unwrap();
        if state.stopped {
            state.writes_waiting += 1;
            self.carrying.changed.notify_all();
            state = self
                .carrying
                .changed
                .wait_while(state, |state| state.stopped)
                .unwrap();
            state.writes_waiting -= 1;
        }
        drop(state);

        self.onto.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.onto.flush()
    }
}
