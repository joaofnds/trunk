//! One `trunk serve` session inside the test process, over in-memory streams, with a
//! small application of the test's own and beats that fall due when the test says.
//! What only the built binary can show is in `serve.rs`.
#![cfg(unix)]

use std::io::{BufRead, BufReader};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use crate::common::serve::answer::Answer;
use crate::common::serve::link::{Carried, Link};
use crate::common::serve::stream::{PipeReader, PipeWriter, pipe, pipe_holding};
use crate::common::serve::viewer::Viewer;
use crate::common::serve::waiting::{DEADLINE, before_the_deadline};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Runtime, State};
use trunk_lib::headless::{self, Headless};
use trunk_lib::serve::{Application, Limits, Pace, Session};

const COMMANDS: &[&[&str]] = &[&["echoes", "held", "panics", "announces"]];

/// What `held` waits on.
struct Hold(Mutex<Receiver<()>>);

#[tauri::command]
async fn echoes(text: String) -> String {
    text
}

#[tauri::command]
async fn held(hold: State<'_, Hold>) -> Result<(), ()> {
    hold.0.lock().unwrap().recv().map_err(|_| ())
}

#[tauri::command]
async fn panics() {
    panic!("a command that panics");
}

#[expect(
    clippy::disallowed_methods,
    reason = "the session reads an event's name and passes on whatever it carries"
)]
#[tauri::command]
async fn announces<R: Runtime>(app: AppHandle<R>) {
    for name in [
        "repo-changed",
        "updates-changed",
        "reviews-changed",
        "settings-open",
        "watch-unavailable",
    ] {
        app.emit(name, format!("about {name}")).unwrap();
    }
}

/// The moments a beat falls due, handed to the session when the test says. The session
/// asks for the next one only after it has acted on the one before.
struct Beats {
    due: Receiver<Instant>,
    asked: Sender<()>,
}

impl Iterator for Beats {
    type Item = Instant;

    fn next(&mut self) -> Option<Instant> {
        self.asked.send(()).ok()?;
        self.due.recv().ok()
    }
}

/// The test's hold on a session's clock and on its `held` commands.
struct Driven {
    session: Session,
    started: Instant,
    beats: Sender<Instant>,
    asked: Receiver<()>,
    held: Sender<()>,
}

/// The application the tests ask, whose `held` commands wait on `release`.
fn four_commands(release: Receiver<()>) -> Application {
    Application::new(COMMANDS, move || {
        Headless::boot(
            headless::builder()
                .manage(Hold(Mutex::new(release)))
                .invoke_handler(tauri::generate_handler![echoes, held, panics, announces]),
        )
    })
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

    /// Let a beat fall due `after` the session began, and return once the session
    /// has acted on it: written a beat, or ended for the silence.
    fn beat_due(&self, after: Duration) {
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

    /// Let one `held` command go.
    fn let_go(&self) {
        self.held.send(()).unwrap();
    }

    /// The session's exit code, once it has ended.
    fn exit_code(self) -> i32 {
        before_the_deadline("the session ends", move || self.session.wait())
    }
}

/// A session with a viewer that reads everything the link carries to it.
struct Served {
    driven: Driven,
    viewer: Viewer,
    link: Link,
}

fn serve(limits: &Limits) -> Served {
    serve_what(four_commands, limits)
}

fn serve_what(application: impl FnOnce(Receiver<()>) -> Application, limits: &Limits) -> Served {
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

/// A session whose first message was read and nothing after it, with
/// the reader's end still open, as a link that has stopped carrying bytes leaves it.
struct Unread {
    driven: Driven,
    output: BufReader<PipeReader>,
    _input: PipeWriter,
}

fn serve_unread() -> Unread {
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

#[test]
fn ends_its_output_and_succeeds_once_its_input_has_closed() {
    let mut served = serve(&Limits::SHIPPED);
    let echoed = served.viewer.send("echoes", json!({ "text": "hello" }));

    served.viewer.close();

    assert_eq!(served.viewer.answer(echoed), Answer::Ok(json!("hello")));
    assert_eq!(served.viewer.rest(), Vec::<Value>::new());
    assert_eq!(served.driven.session.wait(), 0);
}

fn refused(code: &str) -> Answer {
    Answer::Refused { code: code.into() }
}

#[test]
fn refuses_a_command_that_panicked_and_answers_the_next_request() {
    let mut served = serve(&Limits::SHIPPED);

    let panicked = served.viewer.send("panics", json!({}));
    let next = served
        .viewer
        .send("echoes", json!({ "text": "still here" }));
    served.viewer.close();

    assert_eq!(served.viewer.answer(panicked), refused("panicked"));
    assert_eq!(served.viewer.answer(next), Answer::Ok(json!("still here")));
    assert_eq!(served.driven.session.wait(), 0);
}

#[test]
fn refuses_a_request_and_fails_when_its_application_cannot_be_built() {
    let nothing_to_build = |_held| {
        Application::new(COMMANDS, || {
            Err(std::io::Error::other("nothing to build").into())
        })
    };
    let mut served = serve_what(nothing_to_build, &Limits::SHIPPED);

    let asked = served.viewer.send("echoes", json!({ "text": "hello" }));
    let answered = served.viewer.answer(asked);

    assert_eq!(answered, refused("unavailable"));
    assert_eq!(served.driven.exit_code(), 1);
}

#[test]
fn ends_its_output_and_fails_when_the_thread_that_reads_its_input_panics() {
    let panics = |_held| {
        Application::new(COMMANDS, || {
            panic!("an application that panics while it is built")
        })
    };
    let mut served = serve_what(panics, &Limits::SHIPPED);

    let asked = served.viewer.send("echoes", json!({ "text": "hello" }));
    let answered = served.viewer.answer(asked);
    let to_the_end_of_output = served.viewer.rest();

    assert_eq!(answered, refused("panicked"));
    assert_eq!(to_the_end_of_output, Vec::<Value>::new());
    assert_eq!(served.driven.exit_code(), 1);
}

#[test]
fn refuses_a_request_over_the_bound_it_stated_and_answers_the_next_once_one_is_answered() {
    let limits = Limits {
        max_in_flight: 2,
        ..Limits::SHIPPED
    };
    let mut served = serve(&limits);
    let first = served.viewer.send("held", json!({}));
    let second = served.viewer.send("held", json!({}));

    let over = served
        .viewer
        .send("echoes", json!({ "text": "one too many" }));
    let refusal = served.viewer.answer(over);
    served.driven.let_go();
    served.driven.let_go();
    let answered = [served.viewer.answer(first), served.viewer.answer(second)];
    let next = served
        .viewer
        .call("echoes", json!({ "text": "room again" }));

    assert_eq!(served.viewer.hello()["maxInFlight"], json!(2));
    assert_eq!(refusal, refused("busy"));
    assert_eq!(answered, [Answer::Ok(Value::Null), Answer::Ok(Value::Null)]);
    assert_eq!(next, json!("room again"));
}

#[test]
fn pushes_the_repository_events_and_no_other() {
    let mut served = serve(&Limits::SHIPPED);

    served.viewer.call("announces", json!({}));
    served.viewer.close();
    let pushed: Vec<Value> = served
        .viewer
        .rest()
        .into_iter()
        .filter(|message| message.get("event").is_some())
        .collect();

    assert_eq!(
        pushed,
        [
            json!({ "event": "repo-changed", "payload": "about repo-changed" }),
            json!({ "event": "reviews-changed", "payload": "about reviews-changed" }),
            json!({ "event": "watch-unavailable", "payload": "about watch-unavailable" }),
        ]
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the session reads an event's name and passes on whatever it carries"
)]
fn pushes_an_event_its_application_emits_as_it_starts() {
    let emits_as_it_starts = |release| {
        four_commands(release).starting(|headless| {
            headless.app().emit("repo-changed", "as it starts").unwrap();
        })
    };
    let mut served = serve_what(emits_as_it_starts, &Limits::SHIPPED);

    served.viewer.call("echoes", json!({ "text": "hello" }));
    served.viewer.close();
    let to_the_end_of_output = served.viewer.rest();

    assert_eq!(
        to_the_end_of_output,
        [json!({ "event": "repo-changed", "payload": "as it starts" })]
    );
}

const BEAT: Duration = Limits::SHIPPED.beat;

fn beat() -> Value {
    json!({ "beat": 1 })
}

#[test]
fn writes_a_beat_each_time_one_falls_due() {
    let mut served = serve(&Limits::SHIPPED);

    served.driven.beat_due(BEAT);
    let first = served.viewer.next();
    served.driven.beat_due(BEAT * 2);
    let second = served.viewer.next();

    assert_eq!([first, second], [Some(beat()), Some(beat())]);
}

const SILENCE: Duration = Limits::SHIPPED.silence;

#[test]
fn ends_once_it_has_heard_nothing_for_the_limit_it_stated() {
    let mut served = serve(&Limits::SHIPPED);

    served.driven.beat_due(BEAT);
    let first = served.viewer.next();
    served.driven.beat_due(BEAT * 2);
    let second = served.viewer.next();
    served.driven.beat_due(SILENCE);
    let third = served.viewer.next();

    assert_eq!([first, second, third], [Some(beat()), Some(beat()), None]);
    assert_eq!(served.driven.session.wait(), 0);
}

#[test]
fn answers_a_beat_from_the_viewer_when_none_of_its_own_is_due() {
    let mut served = serve(&Limits::SHIPPED);

    served.viewer.write_line(r#"{"beat":1}"#);
    let answered = served.viewer.next();

    assert_eq!(answered, Some(beat()));
}

#[test]
fn a_beat_from_the_viewer_restarts_the_wait() {
    let mut served = serve(&Limits::SHIPPED);
    served.viewer.write_line(r#"{"beat":1}"#);
    let answered = served.viewer.next();

    served.driven.beat_due(BEAT);
    let first = served.viewer.next();
    served.driven.beat_due(SILENCE);
    let at_the_limit = served.viewer.next();
    served.driven.beat_due(BEAT + SILENCE);
    let a_limit_after_the_beat = served.viewer.next();

    assert_eq!(
        [answered, first, at_the_limit, a_limit_after_the_beat],
        [Some(beat()), Some(beat()), Some(beat()), None]
    );
}

#[test]
fn bytes_of_an_unfinished_line_restart_the_wait() {
    let mut served = serve(&Limits::SHIPPED);
    served.viewer.write(br#"{"id":1,"cmd":"echoes","#);
    served.viewer.write(br#""args":{"text":"a long "#);

    served.driven.beat_due(BEAT);
    let first = served.viewer.next();
    served.driven.beat_due(SILENCE);
    let at_the_limit = served.viewer.next();

    assert_eq!([first, at_the_limit], [Some(beat()), Some(beat())]);
}

#[test]
fn ends_once_it_has_heard_nothing_while_nobody_reads_what_it_writes() {
    let unread = serve_unread();

    for after in [BEAT, BEAT * 2, SILENCE] {
        unread.driven.beat_due(after);
    }
    let _still_open = unread.output;

    assert_eq!(unread.driven.exit_code(), 0);
}

#[test]
fn ends_once_a_write_fails_because_nobody_can_read_it() {
    let unread = serve_unread();

    drop(unread.output);
    unread.driven.beat_due(BEAT);

    assert_eq!(unread.driven.exit_code(), 0);
}

const A_BEAT: &str = r#"{"beat":1}"#;

#[test]
fn hears_a_viewer_that_beats_while_a_reply_waits_on_a_link_that_carries_nothing() {
    let mut served = serve(&Limits::SHIPPED);
    served.link.stops_carrying();
    let waiting = served.viewer.send("echoes", json!({ "text": "waiting" }));

    for due in [BEAT, BEAT * 2, SILENCE, SILENCE + BEAT] {
        served.viewer.write_line(A_BEAT);
        served.viewer.write_line(A_BEAT);
        served.driven.beat_due(due);
    }
    served.link.carries_again();
    let answered = served.viewer.answer(waiting);
    let after_it = served.viewer.next();

    assert_eq!(answered, Answer::Ok(json!("waiting")));
    assert_eq!(after_it, Some(beat()));
}

#[test]
fn ends_at_the_limit_while_a_command_waits_to_push_an_event_onto_a_link_that_carries_nothing() {
    let limits = Limits {
        max_unwritten: 1,
        ..Limits::SHIPPED
    };
    let mut served = serve(&limits);
    served.link.stops_carrying();

    served.viewer.send("announces", json!({}));
    served.link.until_a_write_waits();
    for due in [BEAT, BEAT * 2, SILENCE, BEAT + SILENCE] {
        served.driven.beat_due(due);
    }

    assert_eq!(served.driven.exit_code(), 0);
}

#[test]
fn writes_a_reply_that_was_waiting_when_its_input_closed() {
    let mut served = serve(&Limits::SHIPPED);
    served.link.stops_carrying();
    let waiting = served.viewer.send("echoes", json!({ "text": "waiting" }));
    let behind_it = served.viewer.send("echoes", json!({ "text": "behind it" }));

    served.viewer.close();
    served.driven.beat_due(BEAT);
    served.link.carries_again();
    let answered = [
        served.viewer.answer(waiting),
        served.viewer.answer(behind_it),
    ];

    assert_eq!(
        answered,
        [Answer::Ok(json!("waiting")), Answer::Ok(json!("behind it"))]
    );
    assert_eq!(served.driven.exit_code(), 0);
}

#[test]
fn ends_when_a_viewer_leaves_more_refusals_unread_than_it_holds() {
    let limits = Limits {
        max_unwritten: 1,
        ..Limits::SHIPPED
    };
    let mut served = serve(&limits);
    served.link.stops_carrying();

    served
        .viewer
        .write_line("no request, taken up by the writer");
    served.viewer.write_line("no request, held");
    served
        .viewer
        .write_line("no request, one more than it holds");

    assert_eq!(served.driven.exit_code(), 0);
}
