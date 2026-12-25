use std::path::Path;
use ts_rs::TS;

use serde::{Deserialize, Serialize};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::git_path::display_git_path;
use trunk_git::line_origin::{Refusal, UncommittedChange};
use trunk_git::press::{Press, PressStart, press};

use crate::shown_lines::ShownLines;

#[derive(Debug, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum HistoryPress {
    Pressed {
        steps: Vec<ShownStep>,
        starts: Vec<ShownStart>,
    },
    Refused {
        reason: Refusal,
    },
}

#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub(crate) struct ShownStep {
    pub change: UncommittedChange,
}

/// A commit's file a press reached, with the block of its lines the press follows, or
/// none where it was reached only between two lines.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub(crate) struct ShownStart {
    pub commit: CommitId,
    pub path: String,
    pub lines: Option<LineSpan>,
}

impl From<PressStart> for ShownStart {
    fn from(start: PressStart) -> Self {
        Self {
            commit: start.start.commit,
            path: display_git_path(&start.start.path).0,
            lines: start.lines.map(|lines| LineSpan {
                first: *lines.start(),
                last: *lines.end(),
            }),
        }
    }
}

/// A run of a file's lines, numbered from 1, the first and the last included.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
pub(crate) struct LineSpan {
    pub first: u32,
    pub last: u32,
}

pub(crate) fn press_of(dir: &Path, shown: &ShownLines) -> Result<HistoryPress, TrunkError> {
    match shown.version(dir)? {
        Ok(version) => {
            let press = press(&version, shown.lines.clone(), shown.origin)?;
            Ok(pressed(press))
        }
        Err(reason) => Ok(HistoryPress::Refused { reason }),
    }
}

fn pressed(press: Press) -> HistoryPress {
    HistoryPress::Pressed {
        steps: press
            .steps
            .into_iter()
            .map(|step| ShownStep {
                change: step.change,
            })
            .collect(),
        starts: press.starts.into_iter().map(Into::into).collect(),
    }
}

#[cfg(test)]
mod tests;
