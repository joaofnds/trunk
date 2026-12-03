//! One machine's `trunk serve`, behind the `ssh` that started it. The messages are the
//! ones `docs/architecture/serve-wire.md` describes.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};
use trunk_git::error::TrunkError;

use super::{Answer, Settings};
use crate::serve::wire;

/// What a request's answer is handed to.
pub type Answered = Box<dyn FnOnce(Answer) + Send>;

pub struct Connection {
    link: Arc<Mutex<Link>>,
    /// What a request is rejected with when the connection ends before its answer.
    ended: Value,
}

/// The end requests are written to, and the requests written and not yet answered.
struct Link {
    input: ChildStdin,
    next_id: u64,
    unanswered: HashMap<u64, Answered>,
    /// Set once the server's output has ended, after which nothing is answered.
    ended: bool,
}

impl Connection {
    /// Run `ssh` to `machine` with the server as its command, and read past the
    /// server's first message.
    ///
    /// # Errors
    ///
    /// Returns the system's error when `ssh` cannot be started, and
    /// `UnexpectedEof` when its output ends before the server's first message.
    pub fn start(settings: &Settings, machine: &str) -> std::io::Result<Self> {
        let mut child = Command::new(&settings.ssh)
            .args(arguments(machine, &settings.server))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let input = child.stdin.take().expect("the child's input is piped");
        let output = child.stdout.take().expect("the child's output is piped");
        let mut output = BufReader::new(output);

        if let Err(error) = pass_opening(&mut output) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }

        let link = Arc::new(Mutex::new(Link {
            input,
            next_id: 1,
            unanswered: HashMap::new(),
            ended: false,
        }));
        let ended = rejection(
            "connection_ended",
            &format!("The connection to {machine} ended before it answered."),
        );
        let answering = Arc::clone(&link);
        let unanswered = ended.clone();
        std::thread::Builder::new()
            .name("machine-replies".into())
            .spawn(move || {
                deliver(output, &answering);
                end(&answering, &unanswered);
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

    /// Write the request, and hand `answered` its answer when it arrives.
    ///
    /// # Panics
    ///
    /// Panics when the connection's lock is poisoned.
    pub fn send(&self, command: &str, arguments: Map<String, Value>, answered: Answered) {
        let mut link = self.link.lock().unwrap();
        let id = link.next_id;
        link.next_id += 1;
        let request = json!({ "id": id, "cmd": command, "args": arguments });

        if link.ended
            || link
                .input
                .write_all(format!("{request}\n").as_bytes())
                .is_err()
        {
            drop(link);
            answered(Err(self.ended.clone()));
            return;
        }

        link.unanswered.insert(id, answered);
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
/// first message.
fn pass_opening(output: &mut impl BufRead) -> std::io::Result<()> {
    while next_line(output)? != wire::MARKER.trim_start().as_bytes() {}
    next_line(output)?;

    Ok(())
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

/// Hand each reply to the request it answers, until the output ends.
fn deliver(mut output: impl BufRead, link: &Mutex<Link>) {
    while let Ok(line) = next_line(&mut output) {
        let Some((id, answer)) = reply(&line) else {
            continue;
        };

        let answered = link.lock().unwrap().unanswered.remove(&id);
        if let Some(answered) = answered {
            answered(answer);
        }
    }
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

    for answered in unanswered.into_values() {
        answered(Err(rejection.clone()));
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

/// A failure of this Trunk's own, in the shape a command rejects with.
pub fn rejection(code: &str, message: &str) -> Value {
    Value::String(TrunkError::new(code, message).to_json())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
