//! `docs/architecture/serve-wire.md` describes the messages.

mod beats;
#[cfg(test)]
mod fixture;
mod link;
mod listened;
mod opening;
mod output;
mod rejections;
mod replies;
mod waiting;

use std::convert::Infallible;
use std::io::BufRead;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use serde_json::{Map, Value, json};
use trunk_git::error::Code;

use super::reach::{Carrier, Failure};
use super::{Answer, Deadline, Heard, Listened, OutOfGrace, Settings, Timed};
use crate::serve::wire::{RefusalCode, RequestId};
use beats::{every, keep_alive};
use link::Link;
use opening::{gives_up, read_opening};
use rejections::refused;
use replies::deliver;
use waiting::{Answered, AssetAnswered, Waiting};

pub(super) use rejections::rejection;
pub(super) use replies::Reported;

pub(super) struct Connection {
    link: Arc<Link>,
    max_request_bytes: usize,
    ended: Value,
}

impl Connection {
    /// `when_ended` is called once, after the stream is let go of.
    ///
    /// The first message is waited for only until `deadline` gives the try up, and the
    /// stream is then let go of too, so a machine that never answers is left holding no
    /// connection.
    ///
    /// The try begins for `deadline` before the stream is reached for, so whatever sees
    /// the try under way can have it given up. `out_of_grace` is called once the try has
    /// gone on for longer than goes unsaid.
    pub(super) fn start(
        settings: &Settings,
        machine: &str,
        deadline: &Deadline,
        out_of_grace: OutOfGrace,
        reported: impl Fn(Reported) + Send + 'static,
        when_ended: impl FnOnce() + Send + 'static,
    ) -> Result<Self, Failure> {
        let (opened, opening_read) = mpsc::channel();
        deadline.begins(Timed {
            out_of_grace,
            give_up: gives_up(opened.clone()),
        });

        let unreached = opened.clone();
        let Carrier {
            output,
            input,
            held,
            cut,
        } = settings.reach(machine, move |failure| {
            let _ = unreached.send(Err(failure));
        });
        read_opening(output, opened)?;
        let (opening, output) = opening_read
            .recv()
            .expect("the opening is read or given up")?;

        let ended = rejection(
            Code::ConnectionEnded,
            &format!("The connection to {machine} ended before it answered."),
        );
        let connection = Self::over(Link::over(input), ended, opening.max_request_bytes);
        let open = connection.beat_every(opening.beat)?;
        let heard = Heard::default();
        let (listening, over) = mpsc::channel();
        deadline.listens(Listened {
            beat: opening.beat,
            heard: heard.clone(),
            cut,
            over,
        });
        connection.hand_on_replies(output, reported, heard, move || {
            drop(open);
            drop(listening);
            drop(held);
            when_ended();
        })?;

        Ok(connection)
    }

    fn over(link: Link, ended: Value, max_request_bytes: usize) -> Self {
        Self {
            link: Arc::new(link),
            max_request_bytes,
            ended,
        }
    }

    /// The beats stop when what this returns is dropped.
    fn beat_every(&self, interval: Duration) -> std::io::Result<mpsc::Sender<Infallible>> {
        let (open, closed) = mpsc::channel();
        let link = Arc::clone(&self.link);
        std::thread::Builder::new()
            .name("machine-beats".into())
            .spawn(move || keep_alive(&link, every(interval, closed)))?;

        Ok(open)
    }

    fn hand_on_replies(
        &self,
        output: impl BufRead + Send + 'static,
        reported: impl Fn(Reported) + Send + 'static,
        heard: Heard,
        when_ended: impl FnOnce() + Send + 'static,
    ) -> std::io::Result<()> {
        let link = Arc::clone(&self.link);
        let ended = self.ended.clone();

        std::thread::Builder::new()
            .name("machine-replies".into())
            .spawn(move || {
                deliver(output, &link, reported, &heard);
                link.end(&ended);
                when_ended();
            })
            .map(drop)
    }

    /// Also ended when its input could not be written to. Waits for no request being
    /// written, since whoever asks holds the lock on every machine.
    #[must_use]
    pub(crate) fn has_ended(&self) -> bool {
        self.link.has_ended()
    }

    pub(super) fn send(&self, command: &str, arguments: Map<String, Value>, answered: Answered) {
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

    /// `url` names its repository by the path on this connection's machine.
    pub(crate) fn request_asset(&self, url: &str, answered: AssetAnswered) {
        self.write(
            |id| json!({ "id": id, "asset": url }),
            Waiting::Asset(answered),
            || true,
        );
    }

    fn write(
        &self,
        request: impl FnOnce(RequestId) -> Value,
        waiting: Waiting,
        admit: impl FnOnce() -> bool,
    ) {
        if let Err((unsent, answer)) = self.sent(request, waiting, admit) {
            unsent.answer(answer);
        }
    }

    /// Admit requests in wire order under the lock that ends the connection. A
    /// close must see a preceding open even when its write blocks. A request waits
    /// for its answer before it is written, since the answer may arrive before the
    /// write returns.
    fn sent(
        &self,
        request: impl FnOnce(RequestId) -> Value,
        waiting: Waiting,
        admit: impl FnOnce() -> bool,
    ) -> Result<(), (Waiting, Answer)> {
        let mut requests = self.link.requests();
        let id = requests.take_id();
        let mut encoded = request(id).to_string();
        if encoded.len() > self.max_request_bytes {
            return Err((waiting, Err(refused(RefusalCode::Oversized))));
        }

        let mut unanswered = self.link.unanswered();
        if self.link.has_ended() {
            return Err((waiting, Err(self.ended.clone())));
        }

        if !admit() {
            return Err((waiting, Ok(Value::Null)));
        }

        unanswered.insert(id, waiting);
        drop(unanswered);

        encoded.push('\n');
        let written = self.link.write(&mut requests, &encoded);
        drop(requests);
        if written.is_ok() {
            return Ok(());
        }

        self.link
            .waiting_for(id)
            .map_or(Ok(()), |unsent| Err((unsent, Err(self.ended.clone()))))
    }
}

#[cfg(test)]
impl Connection {
    pub(super) fn ended() -> Self {
        let link = Link::over(std::io::sink());
        link.end(&Value::Null);

        Self::over(link, Value::Null, usize::MAX)
    }
}

#[cfg(test)]
mod tests;
