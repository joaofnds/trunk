mod written_lines;

use std::time::Duration;

use serde_json::json;

use super::*;
use written_lines::{arguments, parsed};

#[test]
fn the_first_message_states_the_version_the_home_and_the_limits() {
    let limits = Limits {
        max_in_flight: 2,
        max_request_bytes: 1024,
        max_unwritten: 8,
        beat: Duration::from_secs(5),
        silence: Duration::from_secs(15),
    };

    let hello = hello("/Users/ada", &limits);

    assert_eq!(
        parsed(&hello),
        json!({
            "trunk": env!("CARGO_PKG_VERSION"),
            "home": "/Users/ada",
            "maxInFlight": 2,
            "maxRequestBytes": 1024,
            "beatMs": 5000,
            "silenceMs": 15000,
        })
    );
}

#[test]
fn a_command_request_carries_its_id_its_name_and_its_arguments() {
    let request = Request::parse(br#"{"id":7,"cmd":"get_status","args":{"path":"/r"}}"#);

    assert_eq!(
        request,
        Ok(Request::Command {
            id: RequestId(7),
            name: "get_status".into(),
            arguments: arguments(json!({ "path": "/r" })),
        })
    );
}

#[test]
fn an_asset_request_carries_its_id_and_its_url() {
    let request = Request::parse(br#"{"id":8,"asset":"trunk-asset://localhost/a.png"}"#);

    assert_eq!(
        request,
        Ok(Request::Asset {
            id: RequestId(8),
            url: "trunk-asset://localhost/a.png".into(),
        })
    );
}

#[test]
fn a_beat_is_a_request_for_nothing() {
    assert_eq!(Request::parse(br#"{"beat":1}"#), Ok(Request::Beat));
}

#[test]
fn a_line_that_is_not_json_is_malformed_and_names_no_request() {
    let malformed = Request::parse(b"not json").unwrap_err();

    assert_eq!(malformed.id, None);
}

#[test]
fn a_request_for_nothing_known_is_malformed_and_names_the_request() {
    let malformed = Request::parse(br#"{"id":9,"command":"get_status"}"#).unwrap_err();

    assert_eq!(malformed.id, Some(RequestId(9)));
}

#[test]
fn a_command_without_arguments_is_malformed() {
    let malformed = Request::parse(br#"{"id":9,"cmd":"get_status"}"#).unwrap_err();

    assert_eq!(malformed.id, Some(RequestId(9)));
}

#[test]
fn a_request_that_is_both_a_command_and_an_asset_is_malformed() {
    let malformed =
        Request::parse(br#"{"id":9,"cmd":"get_status","args":{},"asset":"trunk-asset://a"}"#)
            .unwrap_err();

    assert_eq!(malformed.id, Some(RequestId(9)));
}

#[test]
fn a_reply_splices_the_commands_json_unchanged() {
    let reply = ok(RequestId(7), r#"{"b":1,"a":[2.50,"x"]}"#);

    assert_eq!(reply, r#"{"id":7,"ok":{"b":1,"a":[2.50,"x"]}}"#);
}

#[test]
fn a_command_error_is_written_as_json_in_a_string() {
    let reply = failure(
        RequestId(7),
        &json!({ "code": "not_found", "message": "no such\nbranch" }),
    );

    assert_eq!(
        parsed(&reply),
        json!({ "id": 7, "err": r#"{"code":"not_found","message":"no such\nbranch"}"# })
    );
}

#[test]
fn a_rejection_in_plain_words_carries_those_words() {
    let reply = failure(RequestId(7), &json!("Could not list the folder"));

    assert_eq!(
        parsed(&reply),
        json!({ "id": 7, "err": "Could not list the folder" })
    );
}

#[test]
fn a_raw_reply_names_its_length_and_its_type() {
    let reply = raw(RequestId(8), 18234, "image/png");

    assert_eq!(
        parsed(&reply),
        json!({ "id": 8, "bytes": 18234, "mime": "image/png" })
    );
}

#[test]
fn a_refusal_names_the_request_and_says_why_in_a_code() {
    let reply = refused(
        Some(RequestId(7)),
        &RequestRefusal::UnknownCommand("prefs_get"),
    );

    assert_eq!(
        parsed(&reply),
        json!({
            "id": 7,
            "refused": {
                "code": "unknown_command",
                "message": "prefs_get is not a command this server answers",
            },
        })
    );
}

#[test]
fn a_refusal_of_an_unreadable_line_names_no_request() {
    let reply = refused(None, &RequestRefusal::Oversized { limit: 1024 });

    assert_eq!(
        parsed(&reply),
        json!({
            "refused": {
                "code": "oversized",
                "message": "a request is at most 1024 bytes",
            },
        })
    );
}

#[test]
fn an_event_splices_its_payload_unchanged() {
    let message = event(Event {
        name: "repo-changed",
        payload: r#"{"path":"/r","kind":"worktree"}"#,
    });

    assert_eq!(
        message,
        r#"{"event":"repo-changed","payload":{"path":"/r","kind":"worktree"}}"#
    );
}

#[test]
fn no_message_holds_a_raw_newline() {
    let messages = [
        hello("/Users/a\nda", &Limits::SHIPPED),
        failure(RequestId(1), &json!("two\nlines")),
        raw(RequestId(1), 2, "text/plain"),
        refused(
            Some(RequestId(1)),
            &RequestRefusal::Malformed("expected\nvalue".into()),
        ),
    ];

    let broken: Vec<&String> = messages
        .iter()
        .filter(|message| message.contains('\n'))
        .collect();
    assert_eq!(broken, Vec::<&String>::new());
}
