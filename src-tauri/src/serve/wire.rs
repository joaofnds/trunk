use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::Limits;

/// A writer splits what it writes into messages no longer, and a reader takes none
/// longer, so a line of any length the limits allow crosses as many messages as it needs.
pub(crate) const MESSAGE_BYTES: usize = 64 * 1024;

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

/// The viewing machine's number for a request, which the reply carries back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) struct RequestId(pub u64);

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Beat,
    Command {
        id: RequestId,
        name: String,
        arguments: Map<String, Value>,
    },
    Asset {
        id: RequestId,
        url: String,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Malformed {
    pub id: Option<RequestId>,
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
        id: RequestId,
        cmd: String,
        args: Map<String, Value>,
    },
    Asset {
        id: RequestId,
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

fn id_of(line: &[u8]) -> Option<RequestId> {
    let line: Value = serde_json::from_slice(line).ok()?;
    line.get("id")?.as_u64().map(RequestId)
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RequestRefusal<'a> {
    UnknownCommand(&'a str),
    Busy { bound: usize },
    Ending,
    Malformed(String),
    Oversized { limit: usize },
    Panicked,
    Unavailable,
}

impl RequestRefusal<'_> {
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
struct RefusalLine {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<RequestId>,
    refused: Reason,
}

#[derive(Serialize)]
struct Reason {
    code: RefusalCode,
    message: String,
}

pub(crate) fn refused(id: Option<RequestId>, refusal: &RequestRefusal) -> String {
    encoded(&RefusalLine {
        id,
        refused: Reason {
            code: refusal.code(),
            message: refusal.message(),
        },
    })
}

/// `json` is spliced as it is: serde's compact form holds no raw newline.
pub(crate) fn ok(RequestId(id): RequestId, json: &str) -> String {
    format!(r#"{{"id":{id},"ok":{json}}}"#)
}

/// An error is written as JSON inside a string, because that is the only form in which a
/// Trunk of v0.85 or older reads its message.
pub(crate) fn failure(id: RequestId, error: &Value) -> String {
    let written = match error {
        Value::Object(_) => Value::String(error.to_string()),
        words => words.clone(),
    };

    encoded(&json!({ "id": id, "err": written }))
}

pub(crate) fn raw(id: RequestId, length: usize, mime: &str) -> String {
    encoded(&json!({ "id": id, "bytes": length, "mime": mime }))
}

pub(crate) struct Event<'a> {
    pub name: &'a str,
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
