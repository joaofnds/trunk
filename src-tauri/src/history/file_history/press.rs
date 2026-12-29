use std::path::Path;

use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::git_path::ShownPath;
use trunk_git::line_origin::{Refusal, UncommittedChange};
use trunk_git::line_span::LineSpan;
use trunk_git::press::{Press, PressStart, press};
use ts_rs::TS;

use crate::history::shown_lines::ShownLines;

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

#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub(crate) struct ShownStart {
    pub commit: CommitId,
    #[serde(flatten)]
    pub path: ShownPath,
    pub lines: Option<LineSpan>,
}

impl From<PressStart> for ShownStart {
    fn from(start: PressStart) -> Self {
        Self {
            commit: start.start.commit,
            path: (&start.start.path).into(),
            lines: start.lines,
        }
    }
}

pub(crate) fn press_of(dir: &Path, shown: &ShownLines) -> Result<HistoryPress, TrunkError> {
    match shown.version(dir)? {
        Ok(version) => {
            let press = press(&version, shown.lines, shown.origin)?;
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
