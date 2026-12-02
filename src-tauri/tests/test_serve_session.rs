//! One `trunk serve` session inside the test process, over in-memory streams, with a
//! small application of the test's own and beats that fall due when the test says.
//! What only the built binary can show is in `test_serve.rs`.
#![cfg(unix)]

mod common;

use std::io::{BufRead, BufReader};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use common::serve::{
    Answer, PipeReader, PipeWriter, Viewer, before_the_deadline, pipe, pipe_holding,
};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Runtime, State};
use trunk_lib::events;
use trunk_lib::headless::{self, Headless};
use trunk_lib::serve::{Application, Limits, Pace, Session};

const COMMANDS: &[&str] = &["echoes", "held", "panics", "announces"];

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

#[tauri::command]
async fn announces<R: Runtime>(app: AppHandle<R>) {
    for name in events::REPOSITORY.iter().chain(events::APP) {
        app.emit(name, format!("about {name}")).unwrap();
    }
}

/// The test's hold on a session's clock and on its `held` commands.
struct Driven {
    session: Session,
    started: Instant,
    beats: Sender<Instant>,
    held: Sender<()>,
}

impl Driven {
    fn start(input: PipeReader, output: PipeWriter, limits: &Limits) -> Self {
        let (beats, due) = channel();
        let (let_go, release) = channel();
        let started = Instant::now();
        let application = Application::new(COMMANDS, move || {
            Headless::boot(
                headless::builder()
                    .manage(Hold(Mutex::new(release)))
                    .invoke_handler(tauri::generate_handler![echoes, held, panics, announces]),
            )
        });
        let pace = Pace {
            started,
            beats: Box::new(due.into_iter()),
        };

        let session = Session::start(input, output, "/home/ada", limits, pace, application)
            .expect("start the session");

        Self {
            session,
            started,
            beats,
            held: let_go,
        }
    }

    /// Let a beat fall due `after` the session began.
    fn beat_due(&self, after: Duration) {
        self.beats.send(self.started + after).unwrap();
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

/// A session with a viewer that reads everything it writes.
struct Served {
    driven: Driven,
    viewer: Viewer,
}

fn serve(limits: &Limits) -> Served {
    let (to_server, input) = pipe();
    let (output, from_server) = pipe_holding(1024);
    let driven = Driven::start(input, output, limits);

    Served {
        driven,
        viewer: Viewer::connect(to_server, from_server),
    }
}

/// A session whose marker and first message were read and nothing after them, with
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
        for _line in ["", "the marker", "the first message"] {
            output.read_line(&mut String::new()).unwrap();
        }
        output
    });
    let driven = Driven::start(input, output, &Limits::SHIPPED);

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
    served.viewer.close();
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
