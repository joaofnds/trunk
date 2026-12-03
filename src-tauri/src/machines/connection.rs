//! One machine's `trunk serve`, behind the `ssh` that started it. The messages are the
//! ones `docs/architecture/serve-wire.md` describes.

use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::num::NonZeroU64;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Map, Value, json};
use trunk_git::error::TrunkError;

use super::{Answer, Deadline, GiveUp, OutOfGrace, Settings, Timed};
use crate::remote_ops::RemoteProcess;
use crate::serve::wire;
use crate::watcher::RepoChanged;

/// What a command's answer is handed to.
pub type Answered = Box<dyn FnOnce(Answer) + Send>;

/// What an asset's bytes are handed to, or what its request was rejected with.
pub type AssetAnswered = Box<dyn FnOnce(Result<Vec<u8>, Value>) + Send>;

/// A request written and not yet answered, with what its answer is handed to.
enum Waiting {
    Command(Answered),
    Asset(AssetAnswered),
}

impl Waiting {
    /// Hand over the value or the failure a server answered with. A value is no
    /// answer to a request for an asset.
    fn answer(self, answer: Answer) {
        match self {
            Self::Command(answered) => answered(answer),
            Self::Asset(answered) => answered(answer.and_then(|_| Err(mismatch()))),
        }
    }

    /// Hand over the bytes a server answered with, which answer no command.
    fn bytes(self, bytes: Vec<u8>) {
        match self {
            Self::Command(answered) => answered(Err(mismatch())),
            Self::Asset(answered) => answered(Ok(bytes)),
        }
    }
}

/// What a request is rejected with when its server answers a command with bytes or
/// an asset with a value.
fn mismatch() -> Value {
    rejection(
        "machine_misanswered",
        "The other machine answered something else than it was asked.",
    )
}

pub struct Connection {
    link: Arc<Mutex<Link>>,
    /// Whether the server's output has ended, as the link has it, read without
    /// the lock on the link: a request being written holds that lock for as long
    /// as `ssh` takes to read it, and whoever asks this holds the lock on every
    /// machine.
    over: Arc<AtomicBool>,
    /// What a request is rejected with when the connection ends before its answer.
    ended: Value,
}

/// The end requests are written to, and the requests written and not yet answered.
struct Link {
    input: Box<dyn Write + Send>,
    next_id: u64,
    unanswered: HashMap<u64, Waiting>,
    /// Set once the server's output has ended, after which nothing is answered.
    ended: Arc<AtomicBool>,
}

impl Link {
    fn over(input: impl Write + Send + 'static) -> Self {
        Self {
            input: Box::new(input),
            next_id: 1,
            unanswered: HashMap::new(),
            ended: Arc::default(),
        }
    }
}

/// Why no connection was made.
#[derive(Debug)]
pub struct Unreachable {
    /// The system's error when `ssh` cannot be started, `UnexpectedEof` when its
    /// output ends before the server's first message, `TimedOut` when the try was
    /// given up before that message, and `InvalidData` when that message does not
    /// say how often a beat is due.
    reason: std::io::Error,
    /// The last line `ssh` wrote for the user before it gave up, when it wrote any.
    said: Option<String>,
}

/// Why, in the words a user is shown: what `ssh` wrote when its output ended before
/// the server's first message, since only `ssh` knows why it gave up, and the reason
/// otherwise, since what `ssh` wrote on the way to a server that answered is no
/// reason. A try given up for the time it took says so, and then what `ssh` wrote
/// last, which is as far as it got.
impl std::fmt::Display for Unreachable {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.said, self.reason.kind()) {
            (Some(said), std::io::ErrorKind::UnexpectedEof) => formatter.write_str(said),
            (Some(said), std::io::ErrorKind::TimedOut) => {
                write!(formatter, "{}, after ssh wrote: {said}", self.reason)
            }
            _ => self.reason.fmt(formatter),
        }
    }
}

impl From<std::io::Error> for Unreachable {
    fn from(reason: std::io::Error) -> Self {
        Self { reason, said: None }
    }
}

/// Every `ssh` this Trunk started and has not seen end.
///
/// Each leads a process group of its own, and is ended by ending that group, so
/// what an `ssh` started goes with it: the `ssh` a wrapper script runs, and the
/// one that reaches a machine it jumps through. Ending the `ssh` alone leaves
/// those running, and one of them that still waits to connect reads no input, so
/// it would not notice that nothing is left to talk to. A group of its own takes
/// the `ssh` out of the group a terminal interrupts, as it does the git this Trunk
/// runs for a fetch or a push.
#[derive(Default)]
pub struct Started(Mutex<Running>);

#[derive(Default)]
struct Running {
    /// The process of each `ssh`, which is also the id of its group. One is here
    /// until just before it is waited for, so none names a process of anything else.
    groups: HashSet<u32>,
    /// Set once this Trunk is quitting, after which no `ssh` is started.
    quitting: bool,
}

impl Started {
    /// Start `ssh`, unless this Trunk is quitting. It is started under the lock
    /// that `end_all` takes, so none is started while the ones running are ended,
    /// and no two are started at the same moment: on macOS a child started while
    /// another thread makes the pipes of its own is born holding them.
    fn start(self: &Arc<Self>, ssh: &mut Command) -> std::io::Result<Ssh> {
        let mut running = self.0.lock().unwrap();
        if running.quitting {
            return Err(std::io::Error::other("Trunk is quitting"));
        }

        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(ssh, 0);
        let child = ssh.spawn()?;
        running.groups.insert(child.id());
        drop(running);

        Ok(Ssh {
            child,
            started: Arc::clone(self),
        })
    }

    /// End every `ssh` still running, with what each started, and start none from
    /// now on.
    ///
    /// # Panics
    ///
    /// Panics when the lock on them is poisoned.
    pub fn end_all(&self) {
        let mut running = self.0.lock().unwrap();
        running.quitting = true;

        for &group in &running.groups {
            end_group(group);
        }
    }

    /// Whether `end_all` has ended them, so that an `ssh` which ends from now on
    /// may have been ended by this Trunk.
    ///
    /// # Panics
    ///
    /// Panics when the lock on them is poisoned.
    pub fn has_ended_all(&self) -> bool {
        self.0.lock().unwrap().quitting
    }
}

/// An `ssh` that runs, and is ended with what it started when this is dropped,
/// whichever way that comes about.
struct Ssh {
    child: Child,
    started: Arc<Started>,
}

impl Drop for Ssh {
    fn drop(&mut self) {
        let mut running = self
            .started
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        running.groups.remove(&self.child.id());
        end_group(self.child.id());
        drop(running);

        let _ = self.child.wait();
    }
}

/// End every process of the group that the `ssh` with the process id `leader` leads.
fn end_group(leader: u32) {
    RemoteProcess::background(leader).stop();
}

impl Connection {
    /// The connection over `link`, whose requests are rejected with `ended` once
    /// it has ended.
    fn over(link: Link, ended: Value) -> Self {
        Self {
            over: Arc::clone(&link.ended),
            link: Arc::new(Mutex::new(link)),
            ended,
        }
    }

    /// Run `ssh` to `machine` with the server as its command, read past the server's
    /// first message, and from then on write a beat as often as that message says and
    /// hand `reported` each thing the server reports unasked. The `ssh` is
    /// ended once its output is no longer read, whether it ended or said what cannot
    /// be followed, so no server is left running behind a connection nothing uses.
    /// `when_ended` is called after that, once. The `ssh` is one of `started` for as
    /// long as it runs, and none is run once `started` has ended them all.
    ///
    /// The first message is waited for only until `deadline` gives the try up. The
    /// `ssh` is then ended and waited for, like one whose output ended first, so a
    /// machine that never answers leaves no process behind. The try begins for
    /// `deadline` before `ssh` is started, so whatever sees that `ssh` running can
    /// have the try given up. `out_of_grace` is what `deadline` calls before that,
    /// once the try has gone on for longer than goes unsaid.
    ///
    /// What `ssh` writes for the user goes to a file with no name, since a pipe is
    /// held open by whatever `ssh` leaves running and reading one to its end could
    /// then wait for ever.
    ///
    /// # Errors
    ///
    /// Returns why when no connection was made.
    pub fn start(
        settings: &Settings,
        machine: &str,
        started: &Arc<Started>,
        deadline: &Deadline,
        out_of_grace: OutOfGrace,
        reported: impl Fn(Reported) + Send + 'static,
        when_ended: impl FnOnce() + Send + 'static,
    ) -> Result<Self, Unreachable> {
        let (opened, opening_read) = mpsc::channel();
        deadline.begins(Timed {
            out_of_grace,
            give_up: gives_up(opened.clone()),
        });

        let mut said = tempfile::tempfile()?;
        let mut ssh = started.start(
            Command::new(&settings.ssh)
                .args(arguments(machine, &settings.server))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::from(said.try_clone()?)),
        )?;
        let input = ssh.child.stdin.take().expect("the child's input is piped");
        let output = ssh
            .child
            .stdout
            .take()
            .expect("the child's output is piped");

        let reading = std::thread::Builder::new()
            .name("machine-opening".into())
            .spawn(move || {
                let mut output = BufReader::new(output);
                let _ = opened.send(opening(&mut output).map(|beat| (beat, output)));
            });
        let read = reading.and_then(|_| {
            opening_read
                .recv()
                .expect("the opening is read or given up")
        });
        let (beat, output) = match read {
            Ok(read) => read,
            Err(reason) => {
                drop(ssh);
                return Err(Unreachable {
                    reason,
                    said: last_line(&mut said),
                });
            }
        };

        let ended = rejection(
            "connection_ended",
            &format!("The connection to {machine} ended before it answered."),
        );
        let connection = Self::over(Link::over(input), ended);
        let (open, closed) = mpsc::channel();
        let beating = Arc::clone(&connection.link);
        std::thread::Builder::new()
            .name("machine-beats".into())
            .spawn(move || keep_alive(&beating, every(beat, closed)))?;

        let answering = Arc::clone(&connection.link);
        let unanswered = connection.ended.clone();
        std::thread::Builder::new()
            .name("machine-replies".into())
            .spawn(move || {
                deliver(output, &answering, reported);
                end(&answering, &unanswered);
                drop(open);
                drop(ssh);
                when_ended();
            })?;

        Ok(connection)
    }

    /// Whether the server's output has ended, so that a request needs a new connection.
    #[must_use]
    pub fn has_ended(&self) -> bool {
        self.over.load(Ordering::SeqCst)
    }

    /// Write the command, and hand `answered` its answer when it arrives.
    ///
    /// # Panics
    ///
    /// Panics when the connection's lock is poisoned.
    pub fn send(&self, command: &str, arguments: Map<String, Value>, answered: Answered) {
        self.write(
            |id| json!({ "id": id, "cmd": command, "args": arguments }),
            Waiting::Command(answered),
        );
    }

    /// Ask for the bytes behind the asset URL `url`, which names its repository by
    /// the path on this connection's machine, and hand them to `answered` when they
    /// arrive.
    ///
    /// # Panics
    ///
    /// Panics when the connection's lock is poisoned.
    pub fn request_asset(&self, url: &str, answered: AssetAnswered) {
        self.write(
            |id| json!({ "id": id, "asset": url }),
            Waiting::Asset(answered),
        );
    }

    /// Write the request `request` makes of its id, and keep `waiting` for the answer.
    fn write(&self, request: impl FnOnce(u64) -> Value, waiting: Waiting) {
        let mut link = self.link.lock().unwrap();
        let id = link.next_id;
        link.next_id += 1;
        let request = request(id);

        if link.ended.load(Ordering::SeqCst)
            || link
                .input
                .write_all(format!("{request}\n").as_bytes())
                .is_err()
        {
            drop(link);
            waiting.answer(Err(self.ended.clone()));
            return;
        }

        link.unanswered.insert(id, waiting);
    }
}

#[cfg(test)]
impl Connection {
    /// A connection whose server's output has ended, as one is between its end and
    /// what is done about it.
    pub(super) fn ended() -> Self {
        let link = Link::over(std::io::sink());
        link.ended.store(true, Ordering::SeqCst);

        Self::over(link, Value::Null)
    }
}

/// What gives up a try whose opening `opened` hands on: the try is handed that it
/// took too long, in place of the opening. A try that is over ignores it.
fn gives_up<Opening: Send + 'static>(opened: mpsc::Sender<std::io::Result<Opening>>) -> GiveUp {
    Box::new(move || {
        let _ = opened.send(Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "it did not answer in time",
        )));
    })
}

/// How much of the end of what `ssh` wrote is read for its last line, which is
/// shown to the user and so is no longer than this.
const LAST_LINE_BYTES: u64 = 512;

/// The last line of `said` that says anything, or the end of that line when it is
/// longer than is read.
fn last_line(said: &mut (impl Read + Seek)) -> Option<String> {
    let mut end = Vec::new();
    said.seek(SeekFrom::End(0))
        .and_then(|length| said.seek(SeekFrom::Start(length.saturating_sub(LAST_LINE_BYTES))))
        .ok()?;
    said.take(LAST_LINE_BYTES).read_to_end(&mut end).ok()?;

    String::from_utf8_lossy(&end)
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .map(str::to_owned)
}

/// What `ssh` is run with: no terminal, then `machine` after `--` so that no name is
/// read as an option, then the command the other machine's shell runs.
fn arguments(machine: &str, server: &str) -> [String; 4] {
    [
        "-T".into(),
        "--".into(),
        machine.into(),
        format!("{} serve", quoted(server)),
    ]
}

/// `word` as one word of a shell command, whatever characters it holds.
fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// Read past whatever a shell wrote before the marker, the marker, and the server's
/// first message. Returns how often that message says a beat is due.
fn opening(output: &mut impl BufRead) -> std::io::Result<Duration> {
    while next_line(output)? != wire::MARKER.trim_start().as_bytes() {}
    let hello: Hello = serde_json::from_slice(&next_line(output)?).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "its server's first message was not understood",
        )
    })?;

    Ok(Duration::from_millis(hello.beat_ms.get()))
}

/// What this side reads of the server's first message.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hello {
    beat_ms: NonZeroU64,
}

/// An item each time `interval` of the machine's clock has passed, and none once
/// the other end of `closed` has gone, however far off the next one was. A beat is
/// as rare as a server says, so a thread that slept until the next would outlive
/// its connection by that long, and keep what requests are written to open.
fn every(interval: Duration, closed: mpsc::Receiver<Infallible>) -> impl Iterator<Item = ()> {
    std::iter::from_fn(move || match closed.recv_timeout(interval) {
        Err(mpsc::RecvTimeoutError::Timeout) => Some(()),
        Err(mpsc::RecvTimeoutError::Disconnected) => None,
        Ok(never) => match never {},
    })
}

/// The next line without its newline, or `UnexpectedEof` once the output has ended.
fn next_line(output: &mut impl BufRead) -> std::io::Result<Vec<u8>> {
    let mut line = Vec::new();
    if output.read_until(b'\n', &mut line)? == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "the connection ended before its server answered",
        ));
    }
    if line.ends_with(b"\n") {
        line.pop();
    }

    Ok(line)
}

/// Write a beat each time one falls due, which is what keeps a server that hears
/// nothing else from ending the connection at its silence limit.
fn keep_alive(link: &Mutex<Link>, due: impl Iterator<Item = ()>) {
    for () in due {
        let written = link
            .lock()
            .unwrap()
            .input
            .write_all(format!("{}\n", wire::BEAT).as_bytes());
        if written.is_err() {
            break;
        }
    }
}

/// Hand each reply to the request it answers and each thing the server reports
/// unasked to `reported`, until the output ends or can no longer be followed. A line
/// that is not one message of the wire ends it, since nothing says what follows such
/// a line. So does a raw reply that answers no waiting request, before its bytes are
/// read: nothing asked for them, and where the next message starts is known only by
/// reading them all.
fn deliver(mut output: impl BufRead, link: &Mutex<Link>, reported: impl Fn(Reported)) {
    while let Ok(line) = next_message(&mut output) {
        match line {
            Line::Value { id, ok } => answer(link, id, Ok(ok)),
            Line::Failure { id, err } => answer(link, id, Err(err)),
            Line::Refused { id: Some(id), .. } => answer(link, id, Err(refused())),
            Line::Raw { id, bytes, .. } => {
                if !is_waited_for(link, id) {
                    break;
                }
                let Ok(bytes) = following(&mut output, bytes) else {
                    break;
                };
                if let Some(waiting) = waiting_for(link, id) {
                    waiting.bytes(bytes);
                }
            }
            Line::Event { event, payload } => {
                if let Some(report) = report(&event, payload) {
                    reported(report);
                }
            }
            Line::Refused { id: None, .. } | Line::Beat { .. } => {}
        }
    }
}

/// One line a server writes after its first message. A line that holds the fields of
/// more than one of these, or a field of none, is no line of the wire.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Line {
    Value {
        id: u64,
        ok: Value,
    },
    Failure {
        id: u64,
        err: Value,
    },
    /// `bytes` raw bytes follow the line.
    Raw {
        id: u64,
        bytes: u64,
        #[serde(rename = "mime")]
        _mime: String,
    },
    /// The server turned a request away, or a line it could read no id from.
    Refused {
        id: Option<u64>,
        #[serde(rename = "refused")]
        _refused: Value,
    },
    Event {
        event: String,
        payload: Value,
    },
    Beat {
        #[serde(rename = "beat")]
        _beat: u64,
    },
}

/// The next line as the message it is, or `InvalidData` for a line that is none.
fn next_message(output: &mut impl BufRead) -> std::io::Result<Line> {
    let line = next_line(output)?;

    serde_json::from_slice(&line).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "its server wrote a line that is no message",
        )
    })
}

/// Hand `answer` to the request `id` names, when one still waits.
fn answer(link: &Mutex<Link>, id: u64, answer: Answer) {
    if let Some(waiting) = waiting_for(link, id) {
        waiting.answer(answer);
    }
}

/// Whether a request `id` names waits for its answer.
fn is_waited_for(link: &Mutex<Link>, id: u64) -> bool {
    link.lock().unwrap().unanswered.contains_key(&id)
}

/// The request `id` names, which no longer waits once this has returned it.
fn waiting_for(link: &Mutex<Link>, id: u64) -> Option<Waiting> {
    link.lock().unwrap().unanswered.remove(&id)
}

/// The `length` bytes that follow a raw reply's line, or `UnexpectedEof` when the
/// output ends before them. They are kept as they arrive, so what a server says of
/// their number reserves no memory.
fn following(output: &mut impl BufRead, length: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let read = output.take(length).read_to_end(&mut bytes)?;
    if (read as u64) < length {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "the connection ended in the middle of a reply",
        ));
    }

    Ok(bytes)
}

/// Mark the connection ended and reject every request still waiting on it. A request
/// sent after this is rejected where it is sent, so none waits for an answer that
/// cannot come.
fn end(link: &Mutex<Link>, rejection: &Value) {
    let unanswered = {
        let mut link = link.lock().unwrap();
        link.ended.store(true, Ordering::SeqCst);
        std::mem::take(&mut link.unanswered)
    };

    for waiting in unanswered.into_values() {
        waiting.answer(Err(rejection.clone()));
    }
}

/// What a request is rejected with when its server turned it away.
fn refused() -> Value {
    rejection(
        "machine_refused",
        "The other machine did not run the command.",
    )
}

/// What a server reports unasked.
#[derive(Debug, PartialEq, Eq)]
pub enum Reported {
    /// A repository it serves changed.
    Change(RepoChanged),
    /// Its machine's review store was written, by a command it ran or by anything
    /// else there, a `trunk review reply` among them.
    ReviewsWritten,
}

/// What an event a server pushed reports. `None` for any other event, so no other
/// event a server pushes is acted on. The payload of its `reviews-changed` is not
/// read: a server names a repository in some and none in others, and each says its
/// store was written.
fn report(event: &str, payload: Value) -> Option<Reported> {
    match event {
        "repo-changed" => serde_json::from_value(payload).ok().map(Reported::Change),
        "reviews-changed" => Some(Reported::ReviewsWritten),
        _ => None,
    }
}

/// A failure of this Trunk's own, in the shape a command rejects with.
pub fn rejection(code: &str, message: &str) -> Value {
    Value::String(TrunkError::new(code, message).to_json())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::Limits;

    fn unreachable(kind: std::io::ErrorKind, said: Option<&str>) -> Unreachable {
        Unreachable {
            reason: std::io::Error::new(kind, "the reason"),
            said: said.map(str::to_owned),
        }
    }

    #[test]
    fn a_machine_whose_ssh_ended_first_is_unreachable_for_what_ssh_wrote() {
        let unreachable = unreachable(std::io::ErrorKind::UnexpectedEof, Some("ssh: gave up"));

        assert_eq!(unreachable.to_string(), "ssh: gave up");
    }

    #[test]
    fn a_machine_whose_ssh_ended_first_and_wrote_nothing_is_unreachable_for_the_reason() {
        let unreachable = unreachable(std::io::ErrorKind::UnexpectedEof, None);

        assert_eq!(unreachable.to_string(), "the reason");
    }

    #[test]
    fn a_machine_whose_server_was_not_understood_is_unreachable_for_the_reason() {
        let unreachable = unreachable(std::io::ErrorKind::InvalidData, Some("Warning: added"));

        assert_eq!(unreachable.to_string(), "the reason");
    }

    #[test]
    fn the_last_line_ssh_wrote_is_read_whole_after_much_else() {
        let noise = "debug1: one more line of noise\n".repeat(1000);
        let mut said = std::io::Cursor::new(format!("{noise}ssh: gave up\n\n"));

        assert_eq!(last_line(&mut said).as_deref(), Some("ssh: gave up"));
    }

    #[test]
    fn a_last_line_longer_than_is_read_keeps_its_end() {
        let mut said = std::io::Cursor::new(format!("{}the end", "x".repeat(5000)));

        let line = last_line(&mut said).unwrap();

        assert_eq!(line.len() as u64, LAST_LINE_BYTES);
        assert!(line.ends_with("xthe end"));
    }

    #[test]
    fn ssh_that_wrote_nothing_has_no_last_line() {
        let mut said = std::io::Cursor::new(String::new());

        assert_eq!(last_line(&mut said), None);
    }

    #[test]
    fn ssh_is_given_the_machine_as_one_argument_after_the_options_end() {
        assert_eq!(
            arguments("-oProxyCommand=evil", "/opt/trunk"),
            ["-T", "--", "-oProxyCommand=evil", "'/opt/trunk' serve"]
        );
    }

    #[test]
    fn the_server_is_one_word_of_the_command_whatever_its_path_holds() {
        let [.., command] = arguments("delta", "/Users/ada/It's here/trunk");

        assert_eq!(command, r"'/Users/ada/It'\''s here/trunk' serve");
    }

    /// What was written to a server, readable after the link took its writing end.
    #[derive(Clone, Default)]
    struct Written(Arc<Mutex<Vec<u8>>>);

    impl Write for Written {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().write(bytes)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Written {
        fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }

    /// What takes nothing written to it until the test lets it, as the pipe to an
    /// `ssh` that has stopped reading does once it is full, and says when a write
    /// to it has begun.
    struct TakesNothing {
        begun: mpsc::Sender<()>,
        until: mpsc::Receiver<()>,
    }

    impl Write for TakesNothing {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let _ = self.begun.send(());
            let _ = self.until.recv();

            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn whether_a_connection_has_ended_is_known_while_a_request_is_being_written_on_it() {
        let (begun, begins) = mpsc::channel();
        let (lets_go, until) = mpsc::channel();
        let taking_nothing = Link::over(TakesNothing { begun, until });
        let connection = Arc::new(Connection::over(taking_nothing, Value::Null));
        let written_on = Arc::clone(&connection);
        let writing = std::thread::spawn(move || {
            written_on.send("get_status", Map::new(), Box::new(|_| {}));
        });
        begins.recv().unwrap();

        let ended = connection.has_ended();

        assert!(!ended);
        drop(lets_go);
        writing.join().unwrap();
    }

    #[test]
    fn a_request_sent_after_the_connection_ended_is_rejected_where_it_is_sent() {
        let connection = Connection::over(Link::over(Written::default()), json!("ended"));
        end(&connection.link, &json!("ended"));
        let (answered, answers) = mpsc::channel();

        connection.send(
            "get_status",
            Map::new(),
            Box::new(move |answer| answered.send(answer).unwrap()),
        );
        drop(connection);

        assert_eq!(answers.recv(), Ok(Err(json!("ended"))));
    }

    #[test]
    fn the_servers_first_message_says_how_often_a_beat_is_due() {
        let hello = wire::hello("/Users/ada", &Limits::SHIPPED);
        let output = format!("Last login: today{}\n{hello}\n", wire::MARKER).into_bytes();

        let beat = opening(&mut output.as_slice()).unwrap();

        assert_eq!(beat, Limits::SHIPPED.beat);
    }

    #[test]
    fn a_beat_is_written_each_time_one_falls_due() {
        let written = Written::default();
        let link = Mutex::new(Link::over(written.clone()));

        keep_alive(&link, std::iter::repeat_n((), 2));

        assert_eq!(written.text(), "{\"beat\":1}\n{\"beat\":1}\n");
    }

    #[test]
    fn no_beat_falls_due_once_the_connection_has_ended_however_far_off_the_next_was() {
        let (open, closed) = mpsc::channel();
        let mut due = every(Duration::MAX, closed);

        drop(open);

        assert_eq!(due.next(), None);
    }

    /// The line a server pushes for an event named `name` that carries `payload`.
    fn pushed(name: &str, payload: &RepoChanged) -> String {
        wire::event(name, &serde_json::to_string(payload).unwrap())
    }

    /// A link with one request of each kind waiting, and what each is answered with.
    fn waiting_for_an_asset_then_a_command() -> (Mutex<Link>, Answers<Vec<u8>>, Answers<Value>) {
        let connection = Connection::over(Link::over(Written::default()), Value::Null);
        let (served, bytes) = std::sync::mpsc::channel();
        let (answered, answers) = std::sync::mpsc::channel();
        connection.request_asset(
            "trunk-asset://a.png",
            Box::new(move |answer| served.send(answer).unwrap()),
        );
        connection.send(
            "get_status",
            Map::new(),
            Box::new(move |answer| answered.send(answer).unwrap()),
        );
        let link = Arc::into_inner(connection.link).unwrap();

        (link, bytes, answers)
    }

    type Answers<T> = std::sync::mpsc::Receiver<Result<T, Value>>;

    /// The code of the failure a request was rejected with.
    fn code_of<T: std::fmt::Debug>(answer: Result<T, Value>) -> String {
        let rejection = answer.unwrap_err();
        let failure: Value = serde_json::from_str(rejection.as_str().unwrap()).unwrap();

        failure["code"].as_str().unwrap().to_owned()
    }

    #[test]
    fn an_asset_is_asked_for_by_its_url() {
        let written = Written::default();
        let connection = Connection::over(Link::over(written.clone()), Value::Null);

        connection.request_asset("trunk-asset://a.png", Box::new(|_| {}));

        assert_eq!(
            written.text(),
            "{\"asset\":\"trunk-asset://a.png\",\"id\":1}\n"
        );
    }

    #[test]
    fn the_bytes_after_a_raw_reply_answer_its_request_whatever_they_hold() {
        let (link, bytes, answers) = waiting_for_an_asset_then_a_command();
        let mut output = wire::raw(1, 4, "image/png").into_bytes();
        output.extend(b"\n\x89\n{\n");
        output.extend(b"{\"id\":2,\"ok\":7}\n");

        deliver(output.as_slice(), &link, |_| {});

        assert_eq!(bytes.recv().unwrap(), Ok(b"\x89\n{\n".to_vec()));
        assert_eq!(answers.recv().unwrap(), Ok(json!(7)));
    }

    #[test]
    fn a_raw_reply_nothing_waits_for_ends_what_is_read_before_its_bytes() {
        let (link, _bytes, _answers) = waiting_for_an_asset_then_a_command();
        let mut output = wire::raw(9, 1, "image/png").into_bytes();
        output.extend(b"\nx{\"id\":2,\"ok\":7}\n");
        let mut unread = output.as_slice();

        deliver(&mut unread, &link, |_| {});

        assert_eq!(unread, b"x{\"id\":2,\"ok\":7}\n");
    }

    #[test]
    fn a_line_of_more_than_one_kind_ends_what_is_read() {
        let (link, _bytes, _answers) = waiting_for_an_asset_then_a_command();
        let mut unread = &b"{\"id\":1,\"bytes\":1,\"ok\":7}\nx{\"id\":2,\"ok\":7}\n"[..];

        deliver(&mut unread, &link, |_| {});

        assert_eq!(unread, b"x{\"id\":2,\"ok\":7}\n");
    }

    #[test]
    fn a_request_whose_raw_reply_is_cut_short_is_rejected_when_the_connection_ends() {
        let (link, bytes, _answers) = waiting_for_an_asset_then_a_command();
        let mut output = wire::raw(1, usize::MAX, "image/png").into_bytes();
        output.extend(b"\n\x89P");

        deliver(output.as_slice(), &link, |_| {});
        end(&link, &json!("ended"));

        assert_eq!(bytes.recv().unwrap(), Err(json!("ended")));
    }

    #[test]
    fn a_failure_to_read_an_asset_rejects_its_request() {
        let (link, bytes, _answers) = waiting_for_an_asset_then_a_command();

        deliver(&b"{\"id\":1,\"err\":\"not_found\"}\n"[..], &link, |_| {});

        assert_eq!(bytes.recv().unwrap(), Err(json!("not_found")));
    }

    #[test]
    fn a_reply_of_the_other_kind_rejects_its_request() {
        let (link, bytes, answers) = waiting_for_an_asset_then_a_command();
        let mut output = b"{\"id\":1,\"ok\":7}\n".to_vec();
        output.extend(wire::raw(2, 1, "application/octet-stream").into_bytes());
        output.extend(b"\nx");

        deliver(output.as_slice(), &link, |_| {});

        assert_eq!(code_of(bytes.recv().unwrap()), "machine_misanswered");
        assert_eq!(code_of(answers.recv().unwrap()), "machine_misanswered");
    }

    #[test]
    fn a_reply_answers_its_request_with_the_commands_value() {
        let (link, _bytes, answers) = waiting_for_an_asset_then_a_command();

        deliver(&b"{\"id\":2,\"ok\":null}\n"[..], &link, |_| {});

        assert_eq!(answers.recv().unwrap(), Ok(Value::Null));
    }

    #[test]
    fn a_reply_rejects_its_request_with_the_commands_own_failure() {
        let (link, _bytes, answers) = waiting_for_an_asset_then_a_command();

        deliver(&b"{\"id\":2,\"err\":\"not_open\"}\n"[..], &link, |_| {});

        assert_eq!(answers.recv().unwrap(), Err(json!("not_open")));
    }

    #[test]
    fn a_refusal_rejects_its_request() {
        let (link, _bytes, answers) = waiting_for_an_asset_then_a_command();
        let refusal = wire::refused(Some(2), &wire::Refusal::Busy { bound: 64 });

        deliver(format!("{refusal}\n").as_bytes(), &link, |_| {});

        assert_eq!(code_of(answers.recv().unwrap()), "machine_refused");
    }

    #[test]
    fn a_line_that_answers_no_request_is_read_past() {
        let (link, _bytes, answers) = waiting_for_an_asset_then_a_command();
        let unavailable = pushed(
            "watch-unavailable",
            &RepoChanged::whole_repo("/Users/ada/trunk"),
        );
        let oversized = wire::refused(None, &wire::Refusal::Oversized { limit: 8 });
        let output = format!(
            "{}\n{unavailable}\n{oversized}\n{{\"id\":2,\"ok\":7}}\n",
            wire::BEAT
        );
        let heard = Mutex::new(Vec::new());

        deliver(output.as_bytes(), &link, |change| {
            heard.lock().unwrap().push(change);
        });

        assert_eq!(heard.into_inner().unwrap(), []);
        assert_eq!(answers.recv().unwrap(), Ok(json!(7)));
    }

    #[test]
    fn each_change_a_server_reports_is_handed_on_between_its_replies() {
        let reported = RepoChanged {
            graph_revision: Some(4),
            ..RepoChanged::whole_repo("/Users/ada/trunk")
        };
        let event = pushed("repo-changed", &reported);
        let output = format!("{{\"id\":1,\"ok\":null}}\n{event}\n{{\"id\":2,\"ok\":null}}\n");
        let link = Mutex::new(Link::over(Written::default()));
        let heard = Mutex::new(Vec::new());

        deliver(output.as_bytes(), &link, |change| {
            heard.lock().unwrap().push(change);
        });

        assert_eq!(heard.into_inner().unwrap(), [Reported::Change(reported)]);
    }
}
