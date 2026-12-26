use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_review::anchor::Anchor;
use trunk_review::content_pin::ContentPin;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::threads::Thread;
use trunk_review::target::{Scope, Target};
use trunk_review::thread_state::ThreadState;

pub(super) fn line(value: &impl Serialize) -> Result<String, TrunkError> {
    let json =
        serde_json::to_string(value).map_err(|e| TrunkError::new(Code::Json, e.to_string()))?;

    Ok(format!("{json}\n"))
}

/// One `threads --json` line.
#[derive(Serialize)]
pub(super) struct ThreadLine<'a> {
    review: &'a ReviewId,
    thread: &'a ThreadId,
    state: ThreadState,
    stale: bool,
    text: &'a str,
    #[serde(flatten)]
    target: TargetJson,
}

impl<'a> ThreadLine<'a> {
    pub(super) fn of(review: &'a ReviewId, thread: &'a Thread) -> Self {
        ThreadLine {
            review,
            thread: &thread.id,
            state: thread.state,
            stale: thread.stale,
            text: &thread.text,
            target: TargetJson::of(&thread.target),
        }
    }
}

/// What a comment is about, as every JSON stream shows it. Optional fields are skipped
/// rather than sent as null: a reader tells a thread's shape by which of `anchor`,
/// `commit_oid` and `content_pin` is present, and a null would read as an anchor.
#[derive(Serialize)]
pub(super) struct TargetJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    anchor: Option<Anchor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    commit_oid: Option<CommitId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    content_pin: Option<PinJson>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    whole_file: bool,
}

impl TargetJson {
    pub(super) fn of(target: &Target) -> Self {
        Self {
            anchor: target.anchor().cloned(),
            commit_oid: target.noted_commit(),
            content_pin: PinJson::of(target),
            whole_file: target.is_whole_file(),
        }
    }
}

/// A content pin as the JSON streams show it. A whole-file pin's block is the
/// entire file, which the comment is about rather than quoting, so its block
/// and ordinal are left out and only the file and its span remain.
#[derive(Serialize)]
struct PinJson {
    file_path: String,
    start_line: u32,
    end_line: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    block: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ordinal: Option<u32>,
}

impl PinJson {
    fn of(target: &Target) -> Option<Self> {
        let Target::CurrentFile { pin, scope } = target else {
            return None;
        };

        Some(match scope {
            Scope::WholeFile => Self::of_whole_file(pin),
            Scope::Lines => Self::of_lines(pin),
        })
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
            start_line: pin.span.start(),
            end_line: pin.span.end(),
            block: None,
            ordinal: None,
        }
    }
}

#[cfg(test)]
mod tests;
