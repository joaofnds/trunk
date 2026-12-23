use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};

use serde_json::{Value, json};

use super::answer::{Answer, Message};
use super::waiting::{DEADLINE, before_the_deadline};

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
