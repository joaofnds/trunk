//! The messages `trunk serve` reads and writes, as text. A message is one line of
//! JSON, optionally followed by exactly the number of raw bytes that line names.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::Limits;

/// The most bytes of the stream one WebSocket message carries, each way. A writer
/// splits what it writes into messages no longer, and a reader takes none longer, so
/// a line of any length the limits allow crosses as many messages as it needs.
pub(crate) const MESSAGE_BYTES: usize = 64 * 1024;

/// The bounds of a WebSocket that carries the stream, which turn away a message
/// longer than `MESSAGE_BYTES`.
#[must_use]
pub(crate) fn carrying() -> tokio_tungstenite::tungstenite::protocol::WebSocketConfig {
    tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(MESSAGE_BYTES))
        .max_frame_size(Some(MESSAGE_BYTES))
}

pub(crate) const BEAT: &str = r#"{"beat":1}"#;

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
pub(crate) fn hello(home: &str, limits: &Limits) -> String {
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
pub(crate) enum Request {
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
pub(crate) struct Malformed {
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
    pub(crate) fn parse(line: &[u8]) -> Result<Self, Malformed> {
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
pub(crate) enum Refusal<'a> {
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
pub(crate) enum RefusalCode {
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

pub(crate) fn refused(id: Option<u64>, refusal: &Refusal) -> String {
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
pub(crate) fn ok(id: u64, json: &str) -> String {
    format!(r#"{{"id":{id},"ok":{json}}}"#)
}

/// A command's own failure. An error is written as JSON inside a string, because that is
/// the only form in which a Trunk of v0.85 or older reads its message.
pub(crate) fn err(id: u64, error: &Value) -> String {
    let written = match error {
        Value::Object(_) => Value::String(error.to_string()),
        words => words.clone(),
    };

    encoded(&json!({ "id": id, "err": written }))
}

/// The line in front of `length` raw bytes.
pub(crate) fn raw(id: u64, length: usize, mime: &str) -> String {
    encoded(&json!({ "id": id, "bytes": length, "mime": mime }))
}

/// An event the backend emitted.
pub(crate) struct Event<'a> {
    pub name: &'a str,
    /// The event's own JSON, spliced as it is.
    pub payload: &'a str,
}

pub(crate) fn event(Event { name, payload }: Event<'_>) -> String {
    format!(r#"{{"event":{},"payload":{payload}}}"#, encoded(&name))
}

fn encoded(message: &impl Serialize) -> String {
    serde_json::to_string(message).expect("a message of strings and numbers serializes")
}

#[cfg(test)]
mod tests;
