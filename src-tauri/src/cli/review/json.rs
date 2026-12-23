//! The shapes every `--json` answer is built from, so one reader parses them all.

use serde::Serialize;
use trunk_git::error::{Code, TrunkError};
use trunk_review::reviewdb::threads::Thread;
use trunk_review::types::{Anchor, ContentPin, ThreadState};

/// `value` as one line of NDJSON, its newline included.
pub(super) fn line(value: &impl Serialize) -> Result<String, TrunkError> {
    let json =
        serde_json::to_string(value).map_err(|e| TrunkError::new(Code::Json, e.to_string()))?;

    Ok(format!("{json}\n"))
}

/// One `threads --json` line. Optional fields are skipped rather than sent as
/// null, exactly as `watch`'s `ThreadAdded` does: a reader tells a thread's
/// shape by which of `anchor`, `commit_oid` and `content_pin` is present, and a
/// null would read as an anchor.
#[derive(Serialize)]
pub(super) struct ThreadLine<'a> {
    review: &'a str,
    thread: &'a str,
    state: ThreadState,
    stale: bool,
    text: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    anchor: Option<&'a Anchor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    commit_oid: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    content_pin: Option<PinJson>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    whole_file: bool,
}

impl<'a> ThreadLine<'a> {
    pub(super) fn of(review: &'a str, thread: &'a Thread) -> Self {
        ThreadLine {
            review,
            thread: &thread.id,
            state: thread.state,
            stale: thread.stale,
            text: &thread.text,
            anchor: thread.anchor.as_ref(),
            commit_oid: thread.commit_oid.as_deref(),
            content_pin: thread
                .content_pin
                .as_ref()
                .map(|pin| PinJson::of(pin, thread.whole_file)),
            whole_file: thread.whole_file,
        }
    }
}

/// A content pin as the JSON streams show it. A whole-file pin's block is the
/// entire file, which the comment is about rather than quoting, so its block
/// and ordinal are left out and only the file and its span remain.
#[derive(Serialize, Clone)]
pub(super) struct PinJson {
    file_path: String,
    start_line: u32,
    end_line: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    block: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ordinal: Option<u32>,
}

impl PinJson {
    /// The pin a thread shows, in the shape its scope calls for.
    pub(super) fn of(pin: &ContentPin, whole_file: bool) -> Self {
        if whole_file {
            Self::of_whole_file(pin)
        } else {
            Self::of_lines(pin)
        }
    }

    fn of_lines(pin: &ContentPin) -> Self {
        Self {
            block: Some(pin.block.clone()),
            ordinal: Some(pin.ordinal),
            ..Self::of_whole_file(pin)
        }
    }

    fn of_whole_file(pin: &ContentPin) -> Self {
        Self {
            file_path: pin.file_path.clone(),
            start_line: pin.start_line,
            end_line: pin.end_line,
            block: None,
            ordinal: None,
        }
    }
}
