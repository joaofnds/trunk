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

/// A home directory and a review store no other test or program shares, and the
/// `trunk` processes that run under them.
pub struct ServeHarness {
    trunk: PathBuf,
    home: Arc<tempfile::TempDir>,
    data_dir: Option<Arc<tempfile::TempDir>>,
    login_shell: PathBuf,
    /// Whether a listener finds sharing's secret where Turn On writes it.
    secret: bool,
    /// How many sessions a listener runs at once, when not as many as it would.
    sessions_at_once: Option<usize>,
    /// Where the copy of `trunk` that only this harness runs is installed.
    installed: Option<Arc<tempfile::TempDir>>,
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
            secret: true,
            sessions_at_once: None,
            installed: None,
        }
    }

    /// Start each listener running no more than `count` sessions at once.
    #[must_use]
    pub const fn with_sessions_at_once(mut self, count: usize) -> Self {
        self.sessions_at_once = Some(count);
        self
    }

    /// Make each of `accounts` one a person signs in to on the listener's Mac, from
    /// now on.
    pub fn accounts_are(&self, accounts: &[&str]) {
        std::fs::write(self.accounts(), as_dscl_prints(accounts)).unwrap();
    }

    /// Make the listener's Mac fail to list its accounts, from now on.
    pub fn accounts_cannot_be_read(&self) {
        std::fs::remove_file(self.accounts()).unwrap();
    }

    fn accounts(&self) -> PathBuf {
        self.home.path().join("accounts.plist")
    }

    /// Start each listener with no secret where Turn On writes it.
    #[must_use]
    pub const fn with_no_secret(mut self) -> Self {
        self.secret = false;
        self
    }

    /// Run a copy of the built `trunk` that only this harness runs, so that
    /// `update_trunk` can replace it.
    #[must_use]
    pub fn with_a_trunk_of_its_own(mut self) -> Self {
        let installed = tempfile::tempdir().unwrap();
        let trunk = installed.path().join("trunk");
        std::fs::copy(&self.trunk, &trunk).unwrap();
        self.trunk = trunk;
        self.installed = Some(Arc::new(installed));
        self
    }

    /// Put another program at the path of the `trunk` this harness runs, as an
    /// update does: a copy, renamed over it.
    pub fn update_trunk(&self) {
        let installed = self
            .installed
            .as_ref()
            .expect("the harness runs a trunk of its own");
        let updated = installed.path().join("trunk.new");
        std::fs::copy(&self.trunk, &updated).unwrap();
        std::fs::rename(&updated, &self.trunk).unwrap();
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

    /// Whether the process started is the parent of the running process `child`,
    /// as `ps` says.
    pub fn is_parent_of(&self, child: u32) -> bool {
        let printed = Command::new("ps")
            .args(["-o", "ppid=", "-p", &child.to_string()])
            .output()
            .expect("run ps");
        assert!(printed.status.success(), "ps knows no process {child}");

        String::from_utf8_lossy(&printed.stdout).trim() == self.pid.to_string()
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

/// The viewer's end of the wire: it writes requests, and reads everything the server
/// writes as messages.
pub struct Viewer {
    input: Option<Box<dyn Write + Send>>,
    messages: Receiver<Message>,
    passed_over: Vec<Message>,
    hello: Value,
    next_id: u64,
}

impl Viewer {
    /// Read the first message.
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

/// Pass on each message until the output ends.
fn read_messages(mut output: impl BufRead, read: &Sender<Message>) {
    let mut line = String::new();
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

/// What the Tailscale client on the server's machine says: delta, signed in as
/// `ada@example.com`.
pub const DELTA_STATUS: &str = r#"{
  "BackendState": "Running",
  "Self": {
    "UserID": 7,
    "DNSName": "delta.tail1234.ts.net.",
    "TailscaleIPs": ["100.111.161.6", "fd7a:115c:a1e0::f135:a107"]
  },
  "User": { "7": { "LoginName": "ada@example.com" } },
  "CurrentTailnet": { "MagicDNSSuffix": "tail1234.ts.net" }
}"#;

/// The secret a listener's harness writes where Turn On writes it.
pub const SECRET: &str = "0123456789abcdef0123456789abcdef";

/// `path` as Tailscale Serve forwards it to the listener, behind the secret.
pub fn through_serve(path: &str) -> String {
    format!("/{SECRET}{path}")
}

/// The login Tailscale Serve names on a request it forwards, or none, as for a
/// tagged device.
pub type Login<'a> = Option<&'a str>;

/// The tailnet address of gamma, which Serve names as the source of a request it
/// forwards from there.
pub const FROM_GAMMA: &str = "X-Forwarded-For: 100.101.102.103\r\n";

/// The account the listener's Mac has when a test names no other.
pub const THE_OWNERS_ACCOUNT: &str = "ada";

/// Records of `accounts`, each one a person signs in to, as dscl prints them.
fn as_dscl_prints(accounts: &[&str]) -> String {
    let records: Vec<String> = accounts
        .iter()
        .zip(501..)
        .map(|(name, uid)| {
            format!(
                "<dict><key>dsAttrTypeStandard:AuthenticationAuthority</key><array><string>;ShadowHash;</string></array><key>dsAttrTypeStandard:RecordName</key><array><string>{name}</string></array><key>dsAttrTypeStandard:UniqueID</key><array><string>{uid}</string></array></dict>"
            )
        })
        .collect();

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><array>{}</array></plist>\n",
        records.concat()
    )
}

/// When a listener's deadlines pass.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Deadlines {
    ByTheClock,
    /// Only when the test says so, through `Listening::passes`.
    Told,
}

impl ServeHarness {
    /// Start `trunk serve --port 0` with a Tailscale client that says `DELTA_STATUS`,
    /// and read where it listens.
    pub fn listen(&self) -> Listening {
        self.listen_with(Deadlines::ByTheClock)
    }

    /// Start `trunk serve --port 0` as `listen` does, with `deadlines`.
    pub fn listen_with(&self, deadlines: Deadlines) -> Listening {
        let (child, client) = self.start_listener(deadlines, &[THE_OWNERS_ACCOUNT]);
        self.listening(child, client)
    }

    /// Start `trunk serve --port 0` on a Mac where each of `accounts` is one a
    /// person signs in to, and wait for it to exit having never listened. A
    /// listener that listens instead is killed at once, so the test fails on what
    /// it said rather than hanging until nextest kills the test and leaves the
    /// listener, in a process group of its own, running.
    pub fn listener_exit(&self, accounts: &[&str]) -> (ExitStatus, String) {
        let (mut child, _client) = self.start_listener(Deadlines::ByTheClock, accounts);
        let output = child.stdout.take().expect("the listener's output is piped");
        let mut server = Server::watch(child, (self.home.clone(), self.data_dir.clone()));
        let mut said = String::new();
        for line in BufReader::new(output).lines() {
            let line = line.unwrap();
            said.push_str(&line);
            said.push('\n');
            if line.starts_with("listening on") {
                signal_group(server.pid, libc::SIGKILL);
                break;
            }
        }

        (server.exit(), said)
    }

    /// Why the listener last exited, as the line it leaves says.
    pub fn last_exit(&self) -> Option<String> {
        let data_dir = self
            .data_dir
            .as_ref()
            .expect("the store is the harness's own");
        let line = std::fs::read_to_string(data_dir.path().join("sharing-last-exit")).ok()?;
        let (_at, reason) = line.trim_end().split_once(' ')?;

        Some(reason.to_owned())
    }

    /// Why the listener refused each connection it kept a reason for, oldest first,
    /// as its refusal log says after each line's time.
    pub fn refusals(&self) -> Vec<String> {
        let data_dir = self
            .data_dir
            .as_ref()
            .expect("the store is the harness's own");
        let log =
            std::fs::read_to_string(data_dir.path().join("sharing-refusals")).unwrap_or_default();

        log.lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(_at, reason)| reason.to_owned())
            .collect()
    }

    fn start_listener(&self, deadlines: Deadlines, accounts: &[&str]) -> (Child, TailscaleStandIn) {
        let client = TailscaleStandIn::install(self.home.path());
        let tailscale = client.program();
        std::fs::set_permissions(
            &tailscale,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();

        let mut command = self.trunk_command();
        command
            .args(["serve", "--port", "0"])
            .env("TRUNK_TAILSCALE", &tailscale)
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        if deadlines == Deadlines::Told {
            command.env("TRUNK_SERVE_DEADLINES", "input");
        }
        self.accounts_are(accounts);
        command.env("TRUNK_ACCOUNTS", self.accounts());
        if let Some(count) = self.sessions_at_once {
            command.env("TRUNK_SERVE_SESSIONS", count.to_string());
        }
        if self.secret {
            let data_dir = self
                .data_dir
                .as_ref()
                .expect("the store is the harness's own");
            std::fs::write(data_dir.path().join("sharing-secret"), SECRET).unwrap();
        }

        (command.spawn().expect("start trunk serve --port 0"), client)
    }

    fn listening(&self, mut child: Child, client: TailscaleStandIn) -> Listening {
        let output = child.stdout.take().expect("the listener's output is piped");
        let deadlines = child.stdin.take().expect("the listener's input is piped");
        let (said, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { return };
                if said.send(line).is_err() {
                    return;
                }
            }
        });
        let first = lines
            .recv_timeout(DEADLINE)
            .expect("the listener says where it listens");
        let address = first
            .strip_prefix("listening on ")
            .unwrap_or_else(|| panic!("the listener said {first:?}"))
            .to_owned();

        Listening {
            server: Server::watch(child, (self.home.clone(), self.data_dir.clone())),
            tailscale: client,
            address,
            lines,
            said: Vec::new(),
            deadlines,
        }
    }
}

/// The Tailscale client a listener asks how its machine stands, which says
/// `DELTA_STATUS`, counts each time it is asked, and fails or waits when told to.
pub struct TailscaleStandIn {
    files: PathBuf,
}

impl TailscaleStandIn {
    fn install(under: &Path) -> Self {
        let files = under.join("tailscale-stand-in");
        std::fs::create_dir_all(&files).unwrap();
        let stand_in = Self { files };
        std::fs::write(stand_in.file("status.json"), DELTA_STATUS).unwrap();
        for fifo in ["asked", "let-go"] {
            let made = Command::new("mkfifo")
                .arg(stand_in.file(fifo))
                .status()
                .unwrap();
            assert!(made.success(), "mkfifo failed");
        }
        let script = format!(
            "#!/bin/sh\necho >> '{count}'\n[ -e '{fails}' ] && exit 1\nif [ -e '{held}' ]; then echo > '{asked}'; read line < '{let_go}'; fi\ncat '{status}'\n",
            count = stand_in.file("count").display(),
            fails = stand_in.file("fails").display(),
            held = stand_in.file("held").display(),
            asked = stand_in.file("asked").display(),
            let_go = stand_in.file("let-go").display(),
            status = stand_in.file("status.json").display(),
        );
        std::fs::write(stand_in.program(), script).unwrap();
        std::fs::set_permissions(
            stand_in.program(),
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();

        stand_in
    }

    fn program(&self) -> PathBuf {
        self.file("tailscale")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.files.join(name)
    }

    /// Have every status asked for from now on fail.
    pub fn fail(&self) {
        std::fs::write(self.file("fails"), "").unwrap();
    }

    /// Have the next status asked for wait until `let_go`.
    pub fn hold(&self) {
        std::fs::write(self.file("held"), "").unwrap();
    }

    /// Returns once a status held has been asked for.
    pub fn wait_until_asked(&self) {
        let asked = self.file("asked");
        before_the_deadline(
            "the listener asks Tailscale how its machine stands",
            move || std::fs::read(asked),
        )
        .unwrap();
    }

    /// Let the status held answer, and answer at once from then on.
    pub fn let_go(&self) {
        std::fs::remove_file(self.file("held")).unwrap();
        let let_go = self.file("let-go");
        before_the_deadline("the held status takes its answer", move || {
            std::fs::write(let_go, "\n")
        })
        .unwrap();
    }

    /// How many times the listener has asked how its machine stands.
    pub fn times_asked(&self) -> usize {
        std::fs::read_to_string(self.file("count")).map_or(0, |count| count.lines().count())
    }
}

/// A running `trunk serve --port`, reached as Tailscale Serve reaches it.
pub struct Listening {
    pub server: Server,
    pub tailscale: TailscaleStandIn,
    address: String,
    lines: Receiver<String>,
    said: Vec<String>,
    deadlines: std::process::ChildStdin,
}

impl Listening {
    /// Tell a listener whose deadlines are told that `deadline` has passed.
    pub fn passes(&mut self, deadline: &str) {
        writeln!(self.deadlines, "{deadline}").unwrap();
    }

    /// Open a WebSocket as Serve forwards one from this machine itself, whose own
    /// address it names as the source.
    ///
    /// # Errors
    ///
    /// The status the listener refused the upgrade with.
    pub fn upgrade_from_this_machine(&self, login: Login) -> Result<Viewer, u16> {
        self.send_upgrade(login, "X-Forwarded-For: 100.111.161.6\r\n", "")
            .answered()
    }

    /// Open a WebSocket as one does that reached the listener's port without
    /// Tailscale Serve, from another account or a container on its machine, whose
    /// path does not start with the secret.
    ///
    /// # Errors
    ///
    /// The status the listener refused the upgrade with.
    pub fn upgrade_not_through_serve(&self, login: Login) -> Result<Viewer, u16> {
        self.send_upgrade_to("/", login, FROM_GAMMA, "").answered()
    }

    /// Open a WebSocket to the listener as Tailscale Serve forwards one from a device
    /// signed in as `login`, and read the session's first message.
    ///
    /// # Errors
    ///
    /// The status the listener refused the upgrade with.
    pub fn upgrade(&self, login: Login) -> Result<Viewer, u16> {
        self.upgrade_with(login, "")
    }

    /// Open a WebSocket as a web page at `origin` does from a device signed in as
    /// `login`, which its browser sends with the page's origin.
    ///
    /// # Errors
    ///
    /// The status the listener refused the upgrade with.
    pub fn upgrade_from_a_web_page(&self, login: Login, origin: &str) -> Result<Viewer, u16> {
        self.upgrade_with(login, &format!("Origin: {origin}\r\n"))
    }

    /// Start opening a WebSocket as `upgrade` does, and return what finishes it.
    pub fn upgrade_waiting(&self, login: Login) -> Upgrading {
        self.send_upgrade(login, FROM_GAMMA, "")
    }

    fn upgrade_with(&self, login: Login, extra: &str) -> Result<Viewer, u16> {
        self.send_upgrade(login, FROM_GAMMA, extra).answered()
    }

    fn send_upgrade(&self, login: Login, source: &str, extra: &str) -> Upgrading {
        self.send_upgrade_to(&through_serve("/"), login, source, extra)
    }

    fn send_upgrade_to(&self, path: &str, login: Login, source: &str, extra: &str) -> Upgrading {
        let login = login.map_or_else(String::new, |login| {
            format!("Tailscale-User-Login: {login}\r\n")
        });
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: delta.tail1234.ts.net:47801\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n{login}{source}{extra}\r\n"
        );

        let (to_server, from_viewer) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
        let (written, from_server) = pipe_holding(1024);
        let (answered, answer) = channel();
        let address = self.address.clone();
        std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(carry(address, request, answered, from_viewer, written));
        });

        Upgrading {
            answer,
            sending: Sending(to_server),
            from_server,
        }
    }

    /// Open a connection that sends nothing, as one stuck before its request does.
    pub fn connect_saying_nothing(&self) -> std::net::TcpStream {
        std::net::TcpStream::connect(&self.address).unwrap()
    }

    /// Tell a listener whose deadlines are told to look whether its Trunk was
    /// updated, and return once it has, so whatever the look said is in `said`
    /// before anything the test does next reaches it.
    pub fn looks(&mut self) {
        let looked = self.looked() + 1;
        self.passes("update");
        while self.looked() < looked {
            let line = self
                .lines
                .recv_timeout(DEADLINE)
                .expect("the listener says more");
            self.said.push(line);
        }
    }

    fn looked(&self) -> usize {
        self.said
            .iter()
            .filter(|line| *line == "passed update")
            .count()
    }

    /// Returns once the listener has said a line that starts with `start`.
    pub fn says(&mut self, start: &str) {
        while !self.said.iter().any(|line| line.starts_with(start)) {
            let line = self
                .lines
                .recv_timeout(DEADLINE)
                .expect("the listener says more");
            self.said.push(line);
        }
    }

    /// Send `request` as it is, and return the response's status.
    pub fn request(&self, request: &str) -> u16 {
        let mut connection = std::net::TcpStream::connect(&self.address).unwrap();
        connection.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        BufReader::new(connection).read_line(&mut response).unwrap();

        status_of(&response)
    }

    /// The process of each session that began, running or ended, in the order they
    /// began, once the listener has said so of `count`.
    pub fn sessions(&mut self, count: usize) -> Vec<u32> {
        let began = |said: &[String]| -> Vec<u32> {
            said.iter()
                .filter_map(|line| line.strip_prefix("session ")?.strip_suffix(" began"))
                .map(|pid| pid.parse().unwrap())
                .collect()
        };
        while began(&self.said).len() < count {
            let line = self
                .lines
                .recv_timeout(DEADLINE)
                .expect("the listener says more");
            self.said.push(line);
        }

        began(&self.said)
    }

    /// Returns once the listener has said the session `pid` ended.
    pub fn ended(&mut self, pid: u32) {
        let ended = format!("session {pid} ended");
        while !self.said.iter().any(|line| line.starts_with(&ended)) {
            let line = self
                .lines
                .recv_timeout(DEADLINE)
                .expect("the listener says more");
            self.said.push(line);
        }
    }

    /// Wait until the listener says it listens again, as it does once it has
    /// replaced itself, reach it where it listens now, and return what it said
    /// before that, from where the test last read.
    pub fn listening_again(&mut self) -> Vec<String> {
        let mut before = Vec::new();
        loop {
            let line = self
                .lines
                .recv_timeout(DEADLINE)
                .expect("the listener says more");
            let again = line.strip_prefix("listening on ").map(str::to_owned);
            self.said.push(line.clone());
            if let Some(address) = again {
                self.address = address;
                return before;
            }
            before.push(line);
        }
    }

    /// Everything the listener said up to now, waiting for nothing.
    pub fn said(&mut self) -> &[String] {
        self.said.extend(self.lines.try_iter());
        &self.said
    }
}

/// An upgrade sent to the listener and not yet answered.
pub struct Upgrading {
    answer: Receiver<u16>,
    sending: Sending,
    from_server: PipeReader,
}

impl Upgrading {
    /// The viewer, once the listener has let the upgrade in.
    ///
    /// # Errors
    ///
    /// The status the listener refused the upgrade with.
    pub fn answered(self) -> Result<Viewer, u16> {
        let status = self
            .answer
            .recv_timeout(DEADLINE)
            .expect("the listener answers");
        if status != 101 {
            return Err(status);
        }

        Ok(Viewer::connect(self.sending, self.from_server))
    }
}

fn status_of(status_line: &str) -> u16 {
    status_line
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("no status in {status_line:?}"))
}

/// The viewer's writes, in messages no longer than the 64 KiB one carries, as the
/// viewing side writes them.
struct Sending(tokio::sync::mpsc::UnboundedSender<Vec<u8>>);

impl Write for Sending {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let message = &bytes[..bytes.len().min(64 * 1024)];
        self.0
            .send(message.to_vec())
            .map(|()| message.len())
            .map_err(|_| std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Send `request` to the listener at `address`, hand `answered` the status it was
/// answered with, and once it is a WebSocket carry the viewer's messages to it and
/// its messages to `written`, until either side ends. The viewer's end closes the
/// WebSocket as a viewer does when it lets go.
async fn carry(
    address: String,
    request: String,
    answered: Sender<u16>,
    mut from_viewer: tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>,
    mut written: PipeWriter,
) {
    use futures_util::{SinkExt, StreamExt};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    use tokio_tungstenite::tungstenite::Message as Frame;
    use tokio_tungstenite::tungstenite::protocol::Role;

    let mut connection = tokio::net::TcpStream::connect(address).await.unwrap();
    connection.write_all(request.as_bytes()).await.unwrap();
    let mut response = tokio::io::BufReader::new(connection);
    let mut status_line = String::new();
    response.read_line(&mut status_line).await.unwrap();
    let status = status_of(&status_line);
    let _ = answered.send(status);
    if status != 101 {
        return;
    }
    let mut header = String::new();
    while header != "\r\n" {
        header.clear();
        response.read_line(&mut header).await.unwrap();
    }

    let socket = tokio_tungstenite::WebSocketStream::from_raw_socket(
        response.into_inner(),
        Role::Client,
        None,
    )
    .await;
    let (mut sink, mut stream) = socket.split();
    loop {
        tokio::select! {
            message = stream.next() => match message {
                Some(Ok(Frame::Binary(bytes))) => {
                    if written.write_all(&bytes).is_err() {
                        return;
                    }
                }
                Some(Ok(Frame::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            },
            sent = from_viewer.recv() => {
                let Some(bytes) = sent else {
                    let _ = sink.close().await;
                    return;
                };
                if sink.send(Frame::Binary(bytes.into())).await.is_err() {
                    return;
                }
            }
        }
    }
}
