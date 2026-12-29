use std::io::{BufRead, BufReader};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use trunk_git::test_repo::{DEADLINE, before_the_deadline};
use trunk_lib::serve::{Application, Limits, Pace, Session};

use super::commands::four_commands;
use crate::common::serve::link::{Carried, Link};
use crate::common::serve::stream::{PipeReader, PipeWriter, pipe, pipe_holding};
use crate::common::serve::viewer::Viewer;

pub(super) struct Beats {
    pub(super) due: Receiver<Instant>,
    pub(super) asked: Sender<()>,
}

impl Iterator for Beats {
    type Item = Instant;

    fn next(&mut self) -> Option<Instant> {
        self.asked.send(()).ok()?;
        self.due.recv().ok()
    }
}

pub(super) struct Driven {
    pub(super) session: Session,
    started: Instant,
    beats: Sender<Instant>,
    pub(super) asked: Receiver<()>,
    pub(super) held: Sender<()>,
}

impl Driven {
    #[expect(
        clippy::disallowed_methods,
        reason = "a session takes the moment it began, which no test reads again"
    )]
    fn start(
        input: PipeReader,
        output: impl std::io::Write + Send + 'static,
        limits: &Limits,
        application: impl FnOnce(Receiver<()>) -> Application,
    ) -> Self {
        let (beats, due) = channel();
        let (asking, asked) = channel();
        let (let_go, release) = channel();
        let started = Instant::now();
        let application = application(release);
        let pace = Pace {
            started,
            beats: Box::new(Beats { due, asked: asking }),
        };

        let session = Session::start(input, output, "/home/ada", limits, pace, application)
            .expect("start the session");
        let driven = Self {
            session,
            started,
            beats,
            asked,
            held: let_go,
        };
        driven.until_the_session_has_acted("on its start");

        driven
    }

    pub(super) fn beat_due(&self, after: Duration) {
        self.beats.send(self.started + after).unwrap();
        self.until_the_session_has_acted("on a beat that fell due");
    }

    /// The session asks for the next beat once it has acted on the last, and never
    /// asks again once it has ended for the silence.
    fn until_the_session_has_acted(&self, on: &str) {
        match self.asked.recv_timeout(DEADLINE) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {}
            Err(RecvTimeoutError::Timeout) => panic!("the session did not act {on}"),
        }
    }

    pub(super) fn let_go(&self) {
        self.held.send(()).unwrap();
    }

    pub(super) fn exit_code(self) -> i32 {
        before_the_deadline("the session ends", move || self.session.wait())
    }
}

pub(super) struct Served {
    pub(super) driven: Driven,
    pub(super) viewer: Viewer,
    pub(super) link: Link,
}

pub(super) fn serve(limits: &Limits) -> Served {
    serve_what(four_commands, limits)
}

pub(super) fn serve_what(
    application: impl FnOnce(Receiver<()>) -> Application,
    limits: &Limits,
) -> Served {
    let (to_server, input) = pipe();
    let (output, from_server) = pipe_holding(1024);
    let (output, link): (Carried<PipeWriter>, Link) = Link::onto(output);
    let driven = Driven::start(input, output, limits, application);

    Served {
        driven,
        viewer: Viewer::connect(to_server, from_server),
        link,
    }
}

pub(super) struct Unread {
    pub(super) driven: Driven,
    pub(super) output: BufReader<PipeReader>,
    _input: PipeWriter,
}

pub(super) fn serve_unread() -> Unread {
    let (to_server, input) = pipe();
    let (output, from_server) = pipe();
    let reading = std::thread::spawn(move || {
        let mut output = BufReader::new(from_server);
        output.read_line(&mut String::new()).unwrap();

        output
    });
    let driven = Driven::start(input, output, &Limits::SHIPPED, four_commands);

    Unread {
        driven,
        output: reading.join().unwrap(),
        _input: to_server,
    }
}

pub(super) fn beat() -> Value {
    json!({ "beat": 1 })
}
