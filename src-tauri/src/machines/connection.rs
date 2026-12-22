//! One session of the Trunk on another machine, over the stream that reaches it. The
//! messages are the ones `docs/architecture/serve-wire.md` describes.

use std::collections::HashMap;
use std::convert::Infallible;
use std::io::{BufRead, BufReader, Read, Write};
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Map, Value, json};
use trunk_git::error::TrunkError;

use super::reach::{Carrier, Unreached, needing_a_change_as};
use super::{Answer, Deadline, GiveUp, Heard, Listened, OutOfGrace, Settings, Timed};
use crate::markup;
use crate::serve::wire::{self, RefusalCode};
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

/// What a request is rejected with when its server answers a command with bytes,
/// an asset with a value, or with markup that holds anything but text.
fn mismatch() -> Value {
    rejection(
        "machine_misanswered",
        "The other machine answered something else than it was asked.",
    )
}

pub struct Connection {
    link: Arc<Mutex<Link>>,
    max_request_bytes: usize,
    /// Whether the server's output has ended, as the link has it, read without
    /// the lock on the link: a request being written holds that lock for as long
    /// as the stream takes it, and whoever asks this holds the lock on every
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

impl Connection {
    /// The connection over `link`, whose requests are rejected with `ended` once
    /// it has ended.
    fn over(link: Link, ended: Value, max_request_bytes: usize) -> Self {
        Self {
            over: Arc::clone(&link.ended),
            link: Arc::new(Mutex::new(link)),
            max_request_bytes,
            ended,
        }
    }

    /// Reach the Trunk on `machine` as `settings` says, read past the server's first
    /// message, and from then on write a beat as often as that message says and hand
    /// `reported` each thing the server reports unasked. The stream is let go of once
    /// its output is no longer read, whether it ended or said what cannot be
    /// followed, which closes the connection and so ends the session there.
    /// `when_ended` is called after that, once.
    ///
    /// The first message is waited for only until `deadline` gives the try up. The
    /// stream is then let go of like one whose output ended first, so a machine that
    /// never answers is left holding no connection. The try begins for `deadline`
    /// before the stream is reached for, so whatever sees the try under way can have
    /// it given up. `out_of_grace` is what `deadline` calls before that, once the try
    /// has gone on for longer than goes unsaid.
    ///
    /// # Errors
    ///
    /// Returns why, in words a user is shown, when no connection was made: the
    /// failure to reach the machine, `TimedOut` when the try was given up before the
    /// server's first message, `UnexpectedEof` when the stream ended before it,
    /// `InvalidData` when that message omits its version, request size limit or beat
    /// interval, and a failure that needs a change when that version is not this one.
    #[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
    pub fn start(
        settings: &Settings,
        machine: &str,
        deadline: &Deadline,
        out_of_grace: OutOfGrace,
        reported: impl Fn(Reported) + Send + 'static,
        when_ended: impl FnOnce() + Send + 'static,
    ) -> std::io::Result<Self> {
        let (opened, opening_read) = mpsc::channel();
        deadline.begins(Timed {
            out_of_grace,
            give_up: gives_up(opened.clone()),
        });

        let Carrier {
            output,
            input,
            held,
            cut,
        } = settings.reach(machine)?;

        let reading = std::thread::Builder::new()
            .name("machine-opening".into())
            .spawn(move || {
                let mut output = BufReader::new(output);
                let _ =
                    opened.send(opening(&mut output, &this_trunk()).map(|hello| (hello, output)));
            });
        let read = reading.and_then(|_| {
            opening_read
                .recv()
                .expect("the opening is read or given up")
        });
        let ((beat, max_request_bytes), output) = match read {
            Ok(read) => read,
            Err(reason) => {
                drop(held);
                return Err(reason);
            }
        };

        let ended = rejection(
            "connection_ended",
            &format!("The connection to {machine} ended before it answered."),
        );
        let connection = Self::over(Link::over(input), ended, max_request_bytes);
        let (open, closed) = mpsc::channel();
        let beating = Arc::clone(&connection.link);
        std::thread::Builder::new()
            .name("machine-beats".into())
            .spawn(move || keep_alive(&beating, every(beat, closed)))?;

        let heard = Heard::default();
        let (listening, over) = mpsc::channel();
        deadline.listens(Listened {
            beat,
            heard: heard.clone(),
            cut,
            over,
        });

        let answering = Arc::clone(&connection.link);
        let unanswered = connection.ended.clone();
        std::thread::Builder::new()
            .name("machine-replies".into())
            .spawn(move || {
                deliver(output, &answering, reported, &heard);
                end(&answering, &unanswered);
                drop(open);
                drop(listening);
                drop(held);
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
        self.send_if(command, &arguments, answered, || true);
    }

    pub(super) fn send_if(
        &self,
        command: &str,
        arguments: &Map<String, Value>,
        answered: Answered,
        admit: impl FnOnce() -> bool,
    ) {
        self.write(
            |id| json!({ "id": id, "cmd": command, "args": arguments }),
            Waiting::Command(answered),
            admit,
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
            || true,
        );
    }

    /// Admit requests in wire order under the lock that ends the connection. A
    /// close must see a preceding open even when its write blocks.
    fn write(
        &self,
        request: impl FnOnce(u64) -> Value,
        waiting: Waiting,
        admit: impl FnOnce() -> bool,
    ) {
        let mut link = self.link.lock().unwrap();
        if link.ended.load(Ordering::SeqCst) {
            drop(link);
            waiting.answer(Err(self.ended.clone()));
            return;
        }

        let id = link.next_id;
        link.next_id += 1;
        let mut encoded = request(id).to_string();

        if encoded.len() > self.max_request_bytes {
            drop(link);
            waiting.answer(Err(refused(RefusalCode::Oversized)));
            return;
        }

        if !admit() {
            drop(link);
            waiting.answer(Ok(Value::Null));
            return;
        }

        encoded.push('\n');
        if link.input.write_all(encoded.as_bytes()).is_err() {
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

        Self::over(link, Value::Null, usize::MAX)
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

/// The version of the Trunk this window runs.
fn this_trunk() -> semver::Version {
    semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo writes a version")
}

/// Read the server's first message. Returns its beat interval and request byte
/// limit or why a server on another Trunk version than `ours` is not followed. The
/// two ends must run one version (`docs/architecture/serve-wire.md`).
fn opening(
    output: &mut impl BufRead,
    ours: &semver::Version,
) -> std::io::Result<(Duration, usize)> {
    let not_understood = || {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "its server's first message was not understood",
        )
    };
    let hello: Hello = serde_json::from_slice(&next_line(output)?).map_err(|_| not_understood())?;
    let theirs = semver::Version::parse(&hello.trunk).map_err(|_| not_understood())?;

    match theirs.cmp(ours) {
        std::cmp::Ordering::Less => Err(needing_a_change_as(
            &format!(
                "it runs Trunk {theirs}, older than this Mac's {ours}, so open Trunk there to update it"
            ),
            Unreached::OtherVersion,
        )),
        std::cmp::Ordering::Greater => Err(needing_a_change_as(
            &format!(
                "it runs Trunk {theirs}, newer than this Mac's {ours}, so update Trunk on this Mac"
            ),
            Unreached::OtherVersion,
        )),
        std::cmp::Ordering::Equal => Ok((
            Duration::from_millis(hello.beat_ms.get()),
            hello.max_request_bytes,
        )),
    }
}

/// What this side reads of the server's first message.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hello {
    trunk: String,
    beat_ms: NonZeroU64,
    max_request_bytes: usize,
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
fn deliver(
    mut output: impl BufRead,
    link: &Mutex<Link>,
    reported: impl Fn(Reported),
    heard: &Heard,
) {
    while let Ok(line) = next_message(&mut output) {
        heard.something();
        match line {
            Line::Value { id, ok } => {
                if let Some(waiting) = waiting_for(link, id) {
                    waiting.answer(markup::sanitized_within(ok).ok_or_else(mismatch));
                }
            }
            Line::Failure { id, err } => answer(link, id, Err(err)),
            Line::Refused {
                id: Some(id),
                refused: reason,
            } => answer(link, id, Err(refused(reason.code))),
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
        refused: Reason,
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

/// Why the server turned a request away.
#[derive(Deserialize)]
struct Reason {
    code: RefusalCode,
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
fn refused(reason: RefusalCode) -> Value {
    let message = match reason {
        RefusalCode::UnknownCommand => {
            "The other machine does not know this command, so it did not run."
        }
        RefusalCode::Busy => {
            "The other machine is busy with other commands, so this one did not run. Try again in a moment."
        }
        RefusalCode::Ending => {
            "Trunk is shutting down on the other machine, so the command did not run."
        }
        RefusalCode::Malformed => {
            "The other machine could not read the command, so it did not run."
        }
        RefusalCode::Oversized => {
            "The command is larger than the other machine accepts, so it did not run."
        }
        RefusalCode::Unavailable => {
            "Trunk could not start on the other machine, so the command did not run."
        }
        RefusalCode::Panicked => {
            return rejection(
                "machine_stopped_partway",
                "The command stopped partway on the other machine and may have changed something. Check before you run it again.",
            );
        }
    };

    rejection("machine_refused", message)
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

    /// What takes nothing written to it until the test lets it, as a stream to a
    /// machine that has stopped reading does once it is full, and says when a write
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
        let connection = Arc::new(Connection::over(taking_nothing, Value::Null, usize::MAX));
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
    fn an_open_is_recorded_before_its_write_can_block() {
        let written = Written::default();
        let connection = Connection::over(Link::over(written.clone()), Value::Null, usize::MAX);
        let mut before_open = None;

        connection.send_if("open_repo", &Map::new(), Box::new(|_| {}), || {
            before_open = Some(written.text());
            true
        });

        assert_eq!(before_open.as_deref(), Some(""));
    }

    #[test]
    fn a_request_sent_after_the_connection_ended_is_rejected_where_it_is_sent() {
        let connection =
            Connection::over(Link::over(Written::default()), json!("ended"), usize::MAX);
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
        let output = format!("{hello}\n").into_bytes();

        let (beat, _) = opening(&mut output.as_slice(), &ours(env!("CARGO_PKG_VERSION"))).unwrap();

        assert_eq!(beat, Limits::SHIPPED.beat);
    }

    fn ours(version: &str) -> semver::Version {
        semver::Version::parse(version).unwrap()
    }

    fn refusal_of_a_server_on(version: &str, ours: &semver::Version) -> std::io::Error {
        let hello = json!({ "trunk": version, "beatMs": 1000, "maxRequestBytes": 1024 });
        let output = format!("{hello}\n").into_bytes();

        opening(&mut output.as_slice(), ours).unwrap_err()
    }

    #[test]
    fn a_server_on_an_older_trunk_is_refused_with_both_versions_and_how_to_update_it() {
        let refusal = refusal_of_a_server_on("0.79.1", &ours("0.79.2"));

        assert_eq!(
            refusal.to_string(),
            "it runs Trunk 0.79.1, older than this Mac's 0.79.2, so open Trunk there to update it"
        );
        assert!(super::super::reach::needs_a_change(&refusal));
        assert_eq!(
            super::super::reach::unreached(&refusal),
            super::super::reach::Unreached::OtherVersion
        );
    }

    #[test]
    fn a_server_on_a_newer_trunk_is_refused_with_both_versions_and_how_to_update_this_mac() {
        let refusal = refusal_of_a_server_on("0.80.0", &ours("0.79.2"));

        assert_eq!(
            refusal.to_string(),
            "it runs Trunk 0.80.0, newer than this Mac's 0.79.2, so update Trunk on this Mac"
        );
        assert!(super::super::reach::needs_a_change(&refusal));
        assert_eq!(
            super::super::reach::unreached(&refusal),
            super::super::reach::Unreached::OtherVersion
        );
    }

    #[test]
    fn a_first_message_with_a_version_that_is_none_is_not_understood() {
        let refusal = refusal_of_a_server_on("latest", &ours("0.79.2"));

        assert_eq!(refusal.kind(), std::io::ErrorKind::InvalidData);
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
        let connection = Connection::over(Link::over(Written::default()), Value::Null, usize::MAX);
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
    fn an_asset_request_exactly_at_the_byte_limit_is_sent() {
        let written = Written::default();
        let request = r#"{"asset":"trunk-asset://a.png","id":1}"#;
        let connection = Connection::over(Link::over(written.clone()), Value::Null, request.len());

        connection.request_asset("trunk-asset://a.png", Box::new(|_| {}));

        assert_eq!(written.text(), format!("{request}\n"));
    }

    #[test]
    fn the_bytes_after_a_raw_reply_answer_its_request_whatever_they_hold() {
        let (link, bytes, answers) = waiting_for_an_asset_then_a_command();
        let mut output = wire::raw(1, 4, "image/png").into_bytes();
        output.extend(b"\n\x89\n{\n");
        output.extend(b"{\"id\":2,\"ok\":7}\n");

        deliver(output.as_slice(), &link, |_| {}, &Heard::default());

        assert_eq!(bytes.recv().unwrap(), Ok(b"\x89\n{\n".to_vec()));
        assert_eq!(answers.recv().unwrap(), Ok(json!(7)));
    }

    #[test]
    fn a_raw_reply_nothing_waits_for_ends_what_is_read_before_its_bytes() {
        let (link, _bytes, _answers) = waiting_for_an_asset_then_a_command();
        let mut output = wire::raw(9, 1, "image/png").into_bytes();
        output.extend(b"\nx{\"id\":2,\"ok\":7}\n");
        let mut unread = output.as_slice();

        deliver(&mut unread, &link, |_| {}, &Heard::default());

        assert_eq!(unread, b"x{\"id\":2,\"ok\":7}\n");
    }

    #[test]
    fn a_line_of_more_than_one_kind_ends_what_is_read() {
        let (link, _bytes, _answers) = waiting_for_an_asset_then_a_command();
        let mut unread = &b"{\"id\":1,\"bytes\":1,\"ok\":7}\nx{\"id\":2,\"ok\":7}\n"[..];

        deliver(&mut unread, &link, |_| {}, &Heard::default());

        assert_eq!(unread, b"x{\"id\":2,\"ok\":7}\n");
    }

    #[test]
    fn a_request_whose_raw_reply_is_cut_short_is_rejected_when_the_connection_ends() {
        let (link, bytes, _answers) = waiting_for_an_asset_then_a_command();
        let mut output = wire::raw(1, usize::MAX, "image/png").into_bytes();
        output.extend(b"\n\x89P");

        deliver(output.as_slice(), &link, |_| {}, &Heard::default());
        end(&link, &json!("ended"));

        assert_eq!(bytes.recv().unwrap(), Err(json!("ended")));
    }

    #[test]
    fn a_failure_to_read_an_asset_rejects_its_request() {
        let (link, bytes, _answers) = waiting_for_an_asset_then_a_command();

        deliver(
            &b"{\"id\":1,\"err\":\"not_found\"}\n"[..],
            &link,
            |_| {},
            &Heard::default(),
        );

        assert_eq!(bytes.recv().unwrap(), Err(json!("not_found")));
    }

    #[test]
    fn a_reply_of_the_other_kind_rejects_its_request() {
        let (link, bytes, answers) = waiting_for_an_asset_then_a_command();
        let mut output = b"{\"id\":1,\"ok\":7}\n".to_vec();
        output.extend(wire::raw(2, 1, "application/octet-stream").into_bytes());
        output.extend(b"\nx");

        deliver(output.as_slice(), &link, |_| {}, &Heard::default());

        assert_eq!(code_of(bytes.recv().unwrap()), "machine_misanswered");
        assert_eq!(code_of(answers.recv().unwrap()), "machine_misanswered");
    }

    #[test]
    fn a_reply_answers_its_request_with_the_commands_value() {
        let (link, _bytes, answers) = waiting_for_an_asset_then_a_command();

        deliver(
            &b"{\"id\":2,\"ok\":null}\n"[..],
            &link,
            |_| {},
            &Heard::default(),
        );

        assert_eq!(answers.recv().unwrap(), Ok(Value::Null));
    }

    #[test]
    fn a_reply_rejects_its_request_with_the_commands_own_failure() {
        let (link, _bytes, answers) = waiting_for_an_asset_then_a_command();

        deliver(
            &b"{\"id\":2,\"err\":\"not_open\"}\n"[..],
            &link,
            |_| {},
            &Heard::default(),
        );

        assert_eq!(answers.recv().unwrap(), Err(json!("not_open")));
    }

    /// What the request waiting in `link` is answered with when its server answers
    /// `ok`.
    fn answered_with(ok: &Value) -> Answer {
        let (link, _bytes, answers) = waiting_for_an_asset_then_a_command();
        let reply = json!({ "id": 2, "ok": ok });

        deliver(
            format!("{reply}\n").as_bytes(),
            &link,
            |_| {},
            &Heard::default(),
        );

        answers.recv().unwrap()
    }

    #[test]
    fn markup_a_server_answers_with_reaches_its_request_as_trunk_renders_markup() {
        let thread = json!({
            "text_html": {
                "markup": "<p class=\"fixed inset-0\">hi<img src=\"https://x\" onerror=\"alert(1)\"></p>"
            }
        });

        let answer = answered_with(&json!([thread]));

        assert_eq!(
            answer,
            Ok(json!([{ "text_html": { "markup": "<p>hi<img src=\"https://x\"></p>" } }]))
        );
    }

    macro_rules! misanswers {
        ($($name:ident => $markup:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    let answer = answered_with(&json!([{ "html": { "markup": $markup } }]));

                    assert_eq!(code_of(answer), "machine_misanswered");
                }
            )*
        };
    }

    misanswers! {
        markup_that_holds_an_object_rejects_its_request => json!({ "a": "<b>" });
        markup_that_holds_a_number_rejects_its_request => json!(1);
        markup_that_holds_null_rejects_its_request => Value::Null;
    }

    /// What the request waiting in a link is rejected with when its server refuses it.
    fn rejected_with(refusal: &wire::Refusal<'_>) -> Value {
        let (link, _bytes, answers) = waiting_for_an_asset_then_a_command();

        deliver(
            format!("{}\n", wire::refused(Some(2), refusal)).as_bytes(),
            &link,
            |_| {},
            &Heard::default(),
        );

        answers.recv().unwrap().unwrap_err()
    }

    macro_rules! refusals {
        ($($name:ident: $refusal:expr => $code:literal, $message:literal;)*) => {
            $(
                #[test]
                fn $name() {
                    assert_eq!(rejected_with(&$refusal), rejection($code, $message));
                }
            )*
        };
    }

    refusals! {
        a_command_the_server_does_not_know_says_so: wire::Refusal::UnknownCommand("prefs_get")
            => "machine_refused", "The other machine does not know this command, so it did not run.";
        a_busy_server_asks_for_another_try: wire::Refusal::Busy { bound: 64 }
            => "machine_refused", "The other machine is busy with other commands, so this one did not run. Try again in a moment.";
        a_server_that_is_ending_says_so: wire::Refusal::Ending
            => "machine_refused", "Trunk is shutting down on the other machine, so the command did not run.";
        a_command_the_server_could_not_read_says_so: wire::Refusal::Malformed("no id".into())
            => "machine_refused", "The other machine could not read the command, so it did not run.";
        a_command_over_the_servers_limit_says_so: wire::Refusal::Oversized { limit: 8 }
            => "machine_refused", "The command is larger than the other machine accepts, so it did not run.";
        a_server_that_could_not_start_says_so: wire::Refusal::Unavailable
            => "machine_refused", "Trunk could not start on the other machine, so the command did not run.";
        a_command_that_panicked_may_have_run: wire::Refusal::Panicked
            => "machine_stopped_partway", "The command stopped partway on the other machine and may have changed something. Check before you run it again.";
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

        deliver(
            output.as_bytes(),
            &link,
            |change| {
                heard.lock().unwrap().push(change);
            },
            &Heard::default(),
        );

        assert_eq!(heard.into_inner().unwrap(), []);
        assert_eq!(answers.recv().unwrap(), Ok(json!(7)));
    }

    macro_rules! drops_the_app_event {
        ($($name:ident => $event:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    let link = Mutex::new(Link::over(Written::default()));
                    let event = wire::event($event, "null");
                    let heard = Mutex::new(Vec::new());

                    deliver(
                        format!("{event}\n").as_bytes(),
                        &link,
                        |reported| heard.lock().unwrap().push(reported),
                        &Heard::default(),
                    );

                    assert_eq!(heard.into_inner().unwrap(), []);
                }
            )*
        };
    }

    drops_the_app_event! {
        an_update_notice_from_a_server_is_dropped => "updates-changed";
        an_ask_to_open_updates_from_a_server_is_dropped => "updates-open";
        an_ask_to_open_settings_from_a_server_is_dropped => "settings-open";
    }

    #[test]
    fn a_beat_a_server_writes_is_heard_on_its_link() {
        let link = Mutex::new(Link::over(Written::default()));
        let heard = Heard::default();

        deliver(
            format!("{}\n", wire::BEAT).as_bytes(),
            &link,
            |_| {},
            &heard,
        );

        assert!(heard.since_asked());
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

        deliver(
            output.as_bytes(),
            &link,
            |change| {
                heard.lock().unwrap().push(change);
            },
            &Heard::default(),
        );

        assert_eq!(heard.into_inner().unwrap(), [Reported::Change(reported)]);
    }
}
