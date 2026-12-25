use std::io::BufRead;
use std::sync::Mutex;

use serde::Deserialize;
use serde_json::Value;

use super::link::{Link, answer, is_waited_for, waiting_for};
use super::listened::ListenedOutput;
use super::output::{following, next_line};
use super::rejections::{mismatch, refused};
use crate::machines::Heard;
use crate::markup;
use crate::serve::wire::RefusalCode;
use crate::state::REVIEWS_CHANGED;
use crate::watcher::{REPO_CHANGED, RepoChanged};

/// Hand each reply to the request it answers and each thing the server reports
/// unasked to `reported`, until the output ends or can no longer be followed. A line
/// that is not one message of the wire ends it, since nothing says what follows such
/// a line. So does a raw reply that answers no waiting request, before its bytes are
/// read: nothing asked for them, and where the next message starts is known only by
/// reading them all.
pub(super) fn deliver(
    output: impl BufRead,
    link: &Mutex<Link>,
    reported: impl Fn(Reported),
    heard: &Heard,
) {
    let mut output = ListenedOutput { output, heard };
    while let Ok(line) = next_message(&mut output) {
        match line {
            Line::Value { id, ok } => {
                if let Some(waiting) = waiting_for(link, id) {
                    waiting.answer(markup::sanitized_within(ok).ok_or_else(mismatch));
                }
            }
            Line::Failure { id, err } => answer(link, id, Err(err)),
            Line::Refused {
                id: Some(id),
                refused: reason,
            } => answer(link, id, Err(refused(reason.code))),
            Line::Raw { id, bytes, .. } => {
                if !is_waited_for(link, id) {
                    break;
                }
                let Ok(bytes) = following(&mut output, bytes) else {
                    break;
                };
                if let Some(waiting) = waiting_for(link, id) {
                    waiting.bytes(bytes);
                }
            }
            Line::Event { event, payload } => {
                if let Some(report) = report(&event, payload) {
                    reported(report);
                }
            }
            Line::Refused { id: None, .. } | Line::Beat { .. } => {}
        }
    }
}

/// One line a server writes after its first message. A line that holds the fields of
/// more than one of these, or a field of none, is no line of the wire.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Line {
    Value {
        id: u64,
        ok: Value,
    },
    Failure {
        id: u64,
        err: Value,
    },
    /// `bytes` raw bytes follow the line.
    Raw {
        id: u64,
        bytes: u64,
        #[serde(rename = "mime")]
        _mime: String,
    },
    /// The server turned a request away, or a line it could read no id from.
    Refused {
        id: Option<u64>,
        refused: Reason,
    },
    Event {
        event: String,
        payload: Value,
    },
    Beat {
        #[serde(rename = "beat")]
        _beat: u64,
    },
}

/// Why the server turned a request away.
#[derive(Deserialize)]
struct Reason {
    code: RefusalCode,
}

/// The next line as the message it is, or `InvalidData` for a line that is none.
fn next_message(output: &mut impl BufRead) -> std::io::Result<Line> {
    let line = next_line(output)?;

    serde_json::from_slice(&line).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "its server wrote a line that is no message",
        )
    })
}

/// What a server reports unasked.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Reported {
    /// A repository it serves changed.
    Change(RepoChanged),
    /// Its machine's review store was written, by a command it ran or by anything
    /// else there, a `trunk review reply` among them.
    ReviewsWritten,
}

/// What an event a server pushed reports. `None` for any other event, so no other
/// event a server pushes is acted on. The payload of its `reviews-changed` is not
/// read: a server names a repository in some and none in others, and each says its
/// store was written.
fn report(event: &str, payload: Value) -> Option<Reported> {
    if event == REPO_CHANGED.name {
        let change = serde_json::from_value(payload).ok()?;
        return Some(Reported::Change(RepoChanged {
            server_replaced: false,
            ..change
        }));
    }

    (event == REVIEWS_CHANGED.name).then_some(Reported::ReviewsWritten)
}

#[cfg(test)]
mod tests;
