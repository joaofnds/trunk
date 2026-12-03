//! One machine's `trunk serve`, behind the `ssh` that started it. The messages are the
//! ones `docs/architecture/serve-wire.md` describes.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::num::NonZeroU64;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Map, Value, json};
use trunk_git::error::TrunkError;

use super::{Answer, Settings};
use crate::serve::wire;
use crate::watcher::RepoChanged;

/// What a command's answer is handed to.
pub type Answered = Box<dyn FnOnce(Answer) + Send>;

/// What an asset's bytes are handed to, or what its request was rejected with.
pub type Fetched = Box<dyn FnOnce(Result<Vec<u8>, Value>) + Send>;

/// A request written and not yet answered, with what its answer is handed to.
enum Waiting {
    Command(Answered),
    Asset(Fetched),
}

impl Waiting {
    /// Hand over the value or the failure a server answered with. A value is no
    /// answer to a request for an asset.
    fn answer(self, answer: Answer) {
        match self {
            Self::Command(answered) => answered(answer),
            Self::Asset(fetched) => fetched(answer.and_then(|_| Err(mismatch()))),
        }
    }

    /// Hand over the bytes a server answered with, which answer no command.
    fn bytes(self, bytes: Vec<u8>) {
        match self {
            Self::Command(answered) => answered(Err(mismatch())),
            Self::Asset(fetched) => fetched(Ok(bytes)),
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
    /// What a request is rejected with when the connection ends before its answer.
    ended: Value,
}

/// The end requests are written to, and the requests written and not yet answered.
struct Link {
    input: Box<dyn Write + Send>,
    next_id: u64,
    unanswered: HashMap<u64, Waiting>,
    /// Set once the server's output has ended, after which nothing is answered.
    ended: bool,
}

impl Link {
    fn over(input: impl Write + Send + 'static) -> Self {
        Self {
            input: Box::new(input),
            next_id: 1,
            unanswered: HashMap::new(),
            ended: false,
        }
    }
}

impl Connection {
    /// Run `ssh` to `machine` with the server as its command, read past the server's
    /// first message, and from then on write a beat as often as that message says and
    /// hand `changed` each change the server reports in a repository. The `ssh` is
    /// ended once its output is no longer read, whether it ended or said what cannot
    /// be followed, so no server is left running behind a connection nothing uses.
    ///
    /// # Errors
    ///
    /// Returns the system's error when `ssh` cannot be started, `UnexpectedEof`
    /// when its output ends before the server's first message, and `InvalidData`
    /// when that message does not say how often a beat is due.
    pub fn start(
        settings: &Settings,
        machine: &str,
        changed: impl Fn(RepoChanged) + Send + 'static,
    ) -> std::io::Result<Self> {
        let mut child = Command::new(&settings.ssh)
            .args(arguments(machine, &settings.server))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let input = child.stdin.take().expect("the child's input is piped");
        let output = child.stdout.take().expect("the child's output is piped");
        let mut output = BufReader::new(output);

        let beat = match opening(&mut output) {
            Ok(beat) => beat,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };

        let link = Arc::new(Mutex::new(Link::over(input)));
        let beating = Arc::clone(&link);
        std::thread::Builder::new()
            .name("machine-beats".into())
            .spawn(move || keep_alive(&beating, every(beat)))?;

        let ended = rejection(
            "connection_ended",
            &format!("The connection to {machine} ended before it answered."),
        );
        let answering = Arc::clone(&link);
        let unanswered = ended.clone();
        std::thread::Builder::new()
            .name("machine-replies".into())
            .spawn(move || {
                deliver(output, &answering, changed);
                end(&answering, &unanswered);
                let _ = child.kill();
                let _ = child.wait();
            })?;

        Ok(Self { link, ended })
    }

    /// Whether the server's output has ended, so that a request needs a new connection.
    ///
    /// # Panics
    ///
    /// Panics when the connection's lock is poisoned.
    pub fn has_ended(&self) -> bool {
        self.link.lock().unwrap().ended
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
    /// the path on this connection's machine, and hand them to `fetched` when they
    /// arrive.
    ///
    /// # Panics
    ///
    /// Panics when the connection's lock is poisoned.
    pub fn read(&self, url: &str, fetched: Fetched) {
        self.write(
            |id| json!({ "id": id, "asset": url }),
            Waiting::Asset(fetched),
        );
    }

    /// Write the request `request` makes of its id, and keep `waiting` for the answer.
    fn write(&self, request: impl FnOnce(u64) -> Value, waiting: Waiting) {
        let mut link = self.link.lock().unwrap();
        let id = link.next_id;
        link.next_id += 1;
        let request = request(id);

        if link.ended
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

/// An item each time `interval` of the machine's clock has passed.
fn every(interval: Duration) -> impl Iterator<Item = ()> {
    std::iter::repeat_with(move || std::thread::sleep(interval))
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

/// Hand each reply to the request it answers and each change in a repository to
/// `changed`, until the output ends or can no longer be followed. A raw reply that
/// answers no waiting request ends it before its bytes are read: nothing asked for
/// them, and where the next message starts is known only by reading them all.
fn deliver(mut output: impl BufRead, link: &Mutex<Link>, changed: impl Fn(RepoChanged)) {
    while let Ok(line) = next_line(&mut output) {
        if let Some(raw) = raw(&line) {
            if !is_waited_for(link, raw.id) {
                break;
            }
            let Ok(bytes) = following(&mut output, raw.bytes) else {
                break;
            };
            if let Some(waiting) = waiting_for(link, raw.id) {
                waiting.bytes(bytes);
            }
        } else if let Some((id, answer)) = reply(&line) {
            if let Some(waiting) = waiting_for(link, id) {
                waiting.answer(answer);
            }
        } else if let Some(change) = change(&line) {
            changed(change);
        }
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

/// The line that says raw bytes follow it: the request they answer and how many.
#[derive(Deserialize)]
struct Raw {
    id: u64,
    bytes: u64,
}

/// What a line says of the bytes that follow it. `None` for a line none follow.
fn raw(line: &[u8]) -> Option<Raw> {
    serde_json::from_slice(line).ok()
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
        link.ended = true;
        std::mem::take(&mut link.unanswered)
    };

    for waiting in unanswered.into_values() {
        waiting.answer(Err(rejection.clone()));
    }
}

/// The request a line answers and the answer it gives it. `None` for a line that
/// answers no request: a beat, an event, or a refusal that names none.
fn reply(line: &[u8]) -> Option<(u64, Answer)> {
    let mut message: Map<String, Value> = serde_json::from_slice(line).ok()?;
    let id = message.get("id")?.as_u64()?;
    let answer = match (message.remove("ok"), message.remove("err")) {
        (Some(value), _) => Ok(value),
        (None, Some(error)) => Err(error),
        (None, None) => Err(rejection(
            "machine_refused",
            "The other machine did not run the command.",
        )),
    };

    Some((id, answer))
}

/// The change in a repository a line reports. `None` for any other line, so no other
/// event a server pushes is acted on.
fn change(line: &[u8]) -> Option<RepoChanged> {
    let Pushed::RepoChanged(change) = serde_json::from_slice(line).ok()?;

    Some(change)
}

/// The events a server pushes that this side reads, each into the payload this
/// Trunk's own backend emits it with.
#[derive(Deserialize)]
#[serde(tag = "event", content = "payload")]
enum Pushed {
    #[serde(rename = "repo-changed")]
    RepoChanged(RepoChanged),
}

/// A failure of this Trunk's own, in the shape a command rejects with.
pub fn rejection(code: &str, message: &str) -> Value {
    Value::String(TrunkError::new(code, message).to_json())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::Limits;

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
    fn a_reply_answers_its_request_with_the_commands_value() {
        assert_eq!(reply(br#"{"id":7,"ok":null}"#), Some((7, Ok(Value::Null))));
    }

    #[test]
    fn a_reply_rejects_its_request_with_the_commands_own_failure() {
        assert_eq!(
            reply(br#"{"id":7,"err":"not_open"}"#),
            Some((7, Err(json!("not_open"))))
        );
    }

    #[test]
    fn a_refusal_rejects_its_request() {
        let refusal = br#"{"id":7,"refused":{"code":"busy","message":"64 requests"}}"#;

        assert_eq!(
            reply(refusal),
            Some((
                7,
                Err(rejection(
                    "machine_refused",
                    "The other machine did not run the command."
                ))
            ))
        );
    }

    #[test]
    fn a_beat_answers_no_request() {
        assert_eq!(reply(br#"{"beat":1}"#), None);
    }

    #[test]
    fn an_event_answers_no_request() {
        assert_eq!(
            reply(br#"{"event":"repo-changed","payload":{"path":"/r"}}"#),
            None
        );
    }

    /// The line a server pushes for an event named `name` that carries `payload`.
    fn pushed(name: &str, payload: &RepoChanged) -> String {
        wire::event(name, &serde_json::to_string(payload).unwrap())
    }

    #[test]
    fn a_change_in_a_repository_is_read_as_the_watcher_reports_it() {
        let reported = RepoChanged {
            graph_revision: Some(4),
            ..RepoChanged::whole_repo("/Users/ada/trunk")
        };
        let line = pushed("repo-changed", &reported);

        assert_eq!(change(line.as_bytes()), Some(reported));
    }

    #[test]
    fn any_other_event_reports_no_change_whatever_it_carries() {
        let line = pushed(
            "watch-unavailable",
            &RepoChanged::whole_repo("/Users/ada/trunk"),
        );

        assert_eq!(change(line.as_bytes()), None);
    }

    /// A link with one request of each kind waiting, and what each is answered with.
    fn waiting_for_an_asset_then_a_command() -> (Mutex<Link>, Answers<Vec<u8>>, Answers<Value>) {
        let connection = Connection {
            link: Arc::new(Mutex::new(Link::over(Written::default()))),
            ended: Value::Null,
        };
        let (read, bytes) = std::sync::mpsc::channel();
        let (answered, answers) = std::sync::mpsc::channel();
        connection.read(
            "trunk-asset://a.png",
            Box::new(move |answer| read.send(answer).unwrap()),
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

    #[test]
    fn an_asset_is_asked_for_by_its_url() {
        let written = Written::default();
        let connection = Connection {
            link: Arc::new(Mutex::new(Link::over(written.clone()))),
            ended: Value::Null,
        };

        connection.read("trunk-asset://a.png", Box::new(|_| {}));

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
    fn a_raw_reply_cut_short_ends_what_is_read_and_answers_nothing() {
        let (link, bytes, _answers) = waiting_for_an_asset_then_a_command();
        let mut output = wire::raw(1, usize::MAX, "image/png").into_bytes();
        output.extend(b"\n\x89P");

        deliver(output.as_slice(), &link, |_| {});

        assert!(bytes.try_recv().is_err());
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

        assert_eq!(bytes.recv().unwrap(), Err(mismatch()));
        assert_eq!(answers.recv().unwrap(), Err(mismatch()));
    }

    #[test]
    fn each_change_a_server_reports_is_handed_on_between_its_replies() {
        let reported = RepoChanged::whole_repo("/Users/ada/trunk");
        let event = pushed("repo-changed", &reported);
        let output = format!("{{\"id\":1,\"ok\":null}}\n{event}\n{{\"beat\":1}}\n");
        let link = Mutex::new(Link::over(Written::default()));
        let heard = Mutex::new(Vec::new());

        deliver(output.as_bytes(), &link, |change| {
            heard.lock().unwrap().push(change);
        });

        assert_eq!(heard.into_inner().unwrap(), [reported]);
    }
}
