use std::collections::VecDeque;
use std::io::{BufReader, Read};
use std::sync::{Arc, mpsc};
use trunk_git::error::Code;

use serde_json::{Map, json};

use super::*;
use crate::machines::Answer;
use crate::machines::connection::Connection;
use crate::machines::connection::fixture::Written;
use crate::machines::connection::link::end;
use crate::machines::connection::rejections::rejection;
use crate::serve::wire;

/// The line a server pushes for an event named `name` that carries `payload`.
fn pushed(name: &str, payload: &RepoChanged) -> String {
    wire::event(wire::Event {
        name,
        payload: &serde_json::to_string(payload).unwrap(),
    })
}

/// A link with one request of each kind waiting, and what each is answered with.
fn waiting_for_an_asset_then_a_command() -> (Mutex<Link>, Answers<Vec<u8>>, Answers<Value>) {
    let connection = Connection::over(Link::over(Written::default()), Value::Null, usize::MAX);
    let (served, bytes) = mpsc::channel();
    let (answered, answers) = mpsc::channel();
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

type Answers<T> = mpsc::Receiver<Result<T, Value>>;

/// The code of the failure a request was rejected with.
fn code_of<T: std::fmt::Debug>(answer: Result<T, Value>) -> String {
    answer.unwrap_err()["code"].as_str().unwrap().to_owned()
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
    ($($name:ident: $refusal:expr => $code:expr, $message:literal;)*) => {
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
        => Code::MachineRefused, "The other machine does not know this command, so it did not run.";
    a_busy_server_asks_for_another_try: wire::Refusal::Busy { bound: 64 }
        => Code::MachineRefused, "The other machine is busy with other commands, so this one did not run. Try again in a moment.";
    a_server_that_is_ending_says_so: wire::Refusal::Ending
        => Code::MachineRefused, "Trunk is shutting down on the other machine, so the command did not run.";
    a_command_the_server_could_not_read_says_so: wire::Refusal::Malformed("no id".into())
        => Code::MachineRefused, "The other machine could not read the command, so it did not run.";
    a_command_over_the_servers_limit_says_so: wire::Refusal::Oversized { limit: 8 }
        => Code::MachineRefused, "The command is larger than the other machine accepts, so it did not run.";
    a_server_that_could_not_start_says_so: wire::Refusal::Unavailable
        => Code::MachineRefused, "Trunk could not start on the other machine, so the command did not run.";
    a_command_that_panicked_may_have_run: wire::Refusal::Panicked
        => Code::MachineStoppedPartway, "The command stopped partway on the other machine and may have changed something. Check before you run it again.";
}

#[test]
fn a_line_that_answers_no_request_is_read_past() {
    let (link, _bytes, answers) = waiting_for_an_asset_then_a_command();
    let unavailable = pushed(
        "watch-unavailable",
        &RepoChanged::whole_repo("/Users/ada/trunk".into()),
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
                let event = wire::event(wire::Event {
                    name: $event,
                    payload: "null",
                });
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

/// A server's output of which a part arrives with each read, and whether its link
/// was heard since the read before.
struct InParts {
    parts: VecDeque<Vec<u8>>,
    heard: Heard,
    heard_before_each: Vec<bool>,
}

impl Read for InParts {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        self.heard_before_each.push(self.heard.since_asked());
        let part = self.parts.pop_front().unwrap_or_default();
        into[..part.len()].copy_from_slice(&part);

        Ok(part.len())
    }
}

/// Whether the link was heard before each read of `parts` and before their end.
fn heard_while_reading(parts: impl IntoIterator<Item = Vec<u8>>) -> Vec<bool> {
    let (link, _bytes, _answers) = waiting_for_an_asset_then_a_command();
    let heard = Heard::default();
    let mut output = InParts {
        parts: parts.into_iter().collect(),
        heard: heard.clone(),
        heard_before_each: Vec::new(),
    };

    deliver(BufReader::new(&mut output), &link, |_| {}, &heard);

    output.heard_before_each
}

#[test]
fn part_of_a_reply_is_heard_on_its_link_before_the_rest_arrives() {
    let heard = heard_while_reading([b"{\"id\":2,".to_vec(), b"\"ok\":7}\n".to_vec()]);

    assert_eq!(heard, [false, true, true]);
}

#[test]
fn part_of_an_assets_bytes_is_heard_on_its_link_before_the_rest_arrives() {
    let mut reply = wire::raw(1, 4, "image/png").into_bytes();
    reply.push(b'\n');

    let heard = heard_while_reading([reply, b"ab".to_vec(), b"cd".to_vec()]);

    assert_eq!(heard, [false, true, true, true]);
}

#[test]
fn each_change_a_server_reports_is_handed_on_between_its_replies() {
    let reported = RepoChanged {
        graph_revision: Some(4),
        ..RepoChanged::whole_repo("/Users/ada/trunk".into())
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

#[test]
fn a_server_is_not_believed_when_it_says_it_took_the_place_of_another() {
    let change = RepoChanged::whole_repo("/Users/ada/trunk".into());
    let claimed = RepoChanged {
        server_replaced: true,
        ..change.clone()
    };

    let heard = report("repo-changed", serde_json::to_value(claimed).unwrap());

    assert_eq!(heard, Some(Reported::Change(change)));
}
