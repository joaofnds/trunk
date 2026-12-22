//! The messages `trunk serve` reads and writes, as text. A message is one line of
//! JSON, optionally followed by exactly the number of raw bytes that line names.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::Limits;

/// The most bytes of the stream one WebSocket message carries, each way. A writer
/// splits what it writes into messages no longer, and a reader takes none longer, so
/// a line of any length the limits allow crosses as many messages as it needs.
pub const MESSAGE_BYTES: usize = 64 * 1024;

/// The bounds of a WebSocket that carries the stream, which turn away a message
/// longer than `MESSAGE_BYTES`.
#[must_use]
pub fn carrying() -> tokio_tungstenite::tungstenite::protocol::WebSocketConfig {
    tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(MESSAGE_BYTES))
        .max_frame_size(Some(MESSAGE_BYTES))
}

pub const BEAT: &str = r#"{"beat":1}"#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Hello<'a> {
    trunk: &'a str,
    home: &'a str,
    max_in_flight: usize,
    max_request_bytes: usize,
    beat_ms: u128,
    silence_ms: u128,
}

/// The first message: the version a viewer compares with its own, the home
/// directory it shortens paths with, and the limits it has to stay inside.
pub fn hello(home: &str, limits: &Limits) -> String {
    encoded(&Hello {
        trunk: env!("CARGO_PKG_VERSION"),
        home,
        max_in_flight: limits.max_in_flight,
        max_request_bytes: limits.max_request_bytes,
        beat_ms: limits.beat.as_millis(),
        silence_ms: limits.silence.as_millis(),
    })
}

/// One line a viewer wrote.
#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    Beat,
    Command {
        id: u64,
        name: String,
        arguments: Map<String, Value>,
    },
    Asset {
        id: u64,
        url: String,
    },
}

/// A line that is no request, with the id it carries when one can be read.
#[derive(Debug, PartialEq, Eq)]
pub struct Malformed {
    pub id: Option<u64>,
    pub reason: String,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Line {
    Beat {
        #[serde(rename = "beat")]
        _beat: u64,
    },
    Command {
        id: u64,
        cmd: String,
        args: Map<String, Value>,
    },
    Asset {
        id: u64,
        asset: String,
    },
}

impl Request {
    pub fn parse(line: &[u8]) -> Result<Self, Malformed> {
        match serde_json::from_slice(line) {
            Ok(Line::Beat { .. }) => Ok(Self::Beat),
            Ok(Line::Command { id, cmd, args }) => Ok(Self::Command {
                id,
                name: cmd,
                arguments: args,
            }),
            Ok(Line::Asset { id, asset }) => Ok(Self::Asset { id, url: asset }),
            Err(_) => Err(Malformed {
                id: id_of(line),
                reason: "a request is a beat, or an id with cmd and args, or an id with asset"
                    .into(),
            }),
        }
    }
}

fn id_of(line: &[u8]) -> Option<u64> {
    let line: Value = serde_json::from_slice(line).ok()?;
    line.get("id")?.as_u64()
}

/// Why the server, and not a command, turned a request away.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal<'a> {
    UnknownCommand(&'a str),
    Busy { bound: usize },
    Ending,
    Malformed(String),
    Oversized { limit: usize },
    Panicked,
    Unavailable,
}

impl Refusal<'_> {
    const fn code(&self) -> RefusalCode {
        match self {
            Self::UnknownCommand(_) => RefusalCode::UnknownCommand,
            Self::Busy { .. } => RefusalCode::Busy,
            Self::Ending => RefusalCode::Ending,
            Self::Malformed(_) => RefusalCode::Malformed,
            Self::Oversized { .. } => RefusalCode::Oversized,
            Self::Panicked => RefusalCode::Panicked,
            Self::Unavailable => RefusalCode::Unavailable,
        }
    }

    fn message(&self) -> String {
        match self {
            Self::UnknownCommand(name) => format!("{name} is not a command this server answers"),
            Self::Busy { bound } => format!("{bound} requests are already in flight"),
            Self::Ending => "the server is ending and takes no more requests".into(),
            Self::Malformed(reason) => reason.clone(),
            Self::Oversized { limit } => format!("a request is at most {limit} bytes"),
            Self::Panicked => "the command panicked and answered nothing".into(),
            Self::Unavailable => "the server could not build what answers requests".into(),
        }
    }
}

/// A refusal as both ends of the wire name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusalCode {
    UnknownCommand,
    Busy,
    Ending,
    Malformed,
    Oversized,
    Panicked,
    Unavailable,
}

#[derive(Serialize)]
struct Refused {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<u64>,
    refused: Reason,
}

#[derive(Serialize)]
struct Reason {
    code: RefusalCode,
    message: String,
}

pub fn refused(id: Option<u64>, refusal: &Refusal) -> String {
    encoded(&Refused {
        id,
        refused: Reason {
            code: refusal.code(),
            message: refusal.message(),
        },
    })
}

/// A command's answer. `json` is what the command serialized, spliced as it is:
/// serde's compact form holds no raw newline.
pub fn ok(id: u64, json: &str) -> String {
    format!(r#"{{"id":{id},"ok":{json}}}"#)
}

/// A command's own failure, exactly as a local invoke rejects with it.
pub fn err(id: u64, error: &Value) -> String {
    encoded(&json!({ "id": id, "err": error }))
}

/// The line in front of `length` raw bytes.
pub fn raw(id: u64, length: usize, mime: &str) -> String {
    encoded(&json!({ "id": id, "bytes": length, "mime": mime }))
}

/// An event the backend emitted. `payload` is the event's own JSON, spliced as it is.
pub fn event(name: &str, payload: &str) -> String {
    format!(r#"{{"event":{},"payload":{payload}}}"#, encoded(&name))
}

fn encoded(message: &impl Serialize) -> String {
    serde_json::to_string(message).expect("a message of strings and numbers serializes")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::time::Duration;

    fn parsed(line: &str) -> Value {
        serde_json::from_str(line).unwrap()
    }

    fn arguments(value: Value) -> serde_json::Map<String, Value> {
        value.as_object().unwrap().clone()
    }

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
                id: 7,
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
                id: 8,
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

        assert_eq!(malformed.id, Some(9));
    }

    #[test]
    fn a_command_without_arguments_is_malformed() {
        let malformed = Request::parse(br#"{"id":9,"cmd":"get_status"}"#).unwrap_err();

        assert_eq!(malformed.id, Some(9));
    }

    #[test]
    fn a_request_that_is_both_a_command_and_an_asset_is_malformed() {
        let malformed =
            Request::parse(br#"{"id":9,"cmd":"get_status","args":{},"asset":"trunk-asset://a"}"#)
                .unwrap_err();

        assert_eq!(malformed.id, Some(9));
    }

    #[test]
    fn a_reply_splices_the_commands_json_unchanged() {
        let reply = ok(7, r#"{"b":1,"a":[2.50,"x"]}"#);

        assert_eq!(reply, r#"{"id":7,"ok":{"b":1,"a":[2.50,"x"]}}"#);
    }

    #[test]
    fn a_command_error_carries_what_the_command_rejected_with() {
        let reply = err(
            7,
            &json!({ "code": "not_found", "message": "no such\nbranch" }),
        );

        assert_eq!(
            parsed(&reply),
            json!({ "id": 7, "err": { "code": "not_found", "message": "no such\nbranch" } })
        );
    }

    #[test]
    fn a_raw_reply_names_its_length_and_its_type() {
        let reply = raw(8, 18234, "image/png");

        assert_eq!(
            parsed(&reply),
            json!({ "id": 8, "bytes": 18234, "mime": "image/png" })
        );
    }

    #[test]
    fn a_refusal_names_the_request_and_says_why_in_a_code() {
        let reply = refused(Some(7), &Refusal::UnknownCommand("prefs_get"));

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
        let reply = refused(None, &Refusal::Oversized { limit: 1024 });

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
        let message = event("repo-changed", r#"{"path":"/r","kind":"worktree"}"#);

        assert_eq!(
            message,
            r#"{"event":"repo-changed","payload":{"path":"/r","kind":"worktree"}}"#
        );
    }

    #[test]
    fn no_message_holds_a_raw_newline() {
        let messages = [
            hello("/Users/a\nda", &Limits::SHIPPED),
            err(1, &json!("two\nlines")),
            raw(1, 2, "text/plain"),
            refused(Some(1), &Refusal::Malformed("expected\nvalue".into())),
        ];

        for message in messages {
            assert!(!message.contains('\n'), "{message:?}");
        }
    }
}
