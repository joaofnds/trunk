use std::io::BufRead;

use serde::Deserialize;
use serde_json::Value;

use super::link::Link;
use super::listened::ListenedOutput;
use super::output::{following, next_line};
use super::rejections::{mismatch, refused};
use crate::machines::Heard;
use crate::markup;
use crate::repo_changed::{REPO_CHANGED, RepoChanged, WhatChanged};
use crate::serve::wire::RefusalCode;
use crate::state::REVIEWS_CHANGED;

/// Hand each reply to the request it answers and each thing the server reports
/// unasked to `reported`, until the output ends or can no longer be followed. A line
/// that is not one message of the wire ends it, since nothing says what follows such
/// a line. So does a raw reply that answers no waiting request, before its bytes are
/// read: nothing asked for them, and where the next message starts is known only by
/// reading them all.
pub(super) fn deliver(
    output: impl BufRead,
    link: &Link,
    reported: impl Fn(Reported),
    heard: &Heard,
) {
    let mut output = ListenedOutput { output, heard };
    while let Ok(line) = next_message(&mut output) {
        match line {
            Line::Value { id, ok } => {
                if let Some(waiting) = link.waiting_for(id) {
                    waiting.answer(markup::sanitized_within(ok).ok_or_else(mismatch));
                }
            }
            Line::Failure { id, err } => link.answer(id, Err(err)),
            Line::Refused {
                id: Some(id),
                refused: reason,
            } => link.answer(id, Err(refused(reason.code))),
            Line::Raw { id, bytes, .. } => {
                if !link.is_waited_for(id) {
                    break;
                }

                let Ok(bytes) = following(&mut output, bytes) else {
                    break;
                };

                if let Some(waiting) = link.waiting_for(id) {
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
    Raw {
        id: u64,
        bytes: u64,
        #[serde(rename = "mime")]
        _mime: String,
    },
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

#[derive(Deserialize)]
struct Reason {
    code: RefusalCode,
}

fn next_message(output: &mut impl BufRead) -> std::io::Result<Line> {
    let line = next_line(output)?;

    serde_json::from_slice(&line).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "its server wrote a line that is no message",
        )
    })
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Reported {
    Change(RepoChanged),
    ReviewsWritten,
}

/// What an event a server pushed reports. `None` for any other event, so no other
/// event a server pushes is acted on. The payload of its `reviews-changed` is not
/// read: a server names a repository in some and none in others, and each says its
/// store was written.
fn report(event: &str, payload: Value) -> Option<Reported> {
    if event == REPO_CHANGED.name {
        let mut reported: RepoChanged = serde_json::from_value(payload).ok()?;
        if reported.change == WhatChanged::ServerReplaced {
            reported.change = WhatChanged::Unscoped;
        }

        return Some(Reported::Change(reported));
    }

    (event == REVIEWS_CHANGED.name).then_some(Reported::ReviewsWritten)
}

#[cfg(test)]
mod tests;
