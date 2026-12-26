use std::ops::RangeInclusive;
use std::path::Path;

use git2::Oid;
use trunk_git::history_start::HistoryStart;
use trunk_git::line_origin::{OriginOptions, UncommittedChange};
use trunk_git::press::PressStart;
use trunk_git::shown_file::ShownFile;

use crate::history::file_history::press::{HistoryPress, ShownStart, ShownStep, press_of};
use crate::history::shown_lines::ShownLines;

pub(super) fn query(shown: ShownFile, path: &str, lines: RangeInclusive<u32>) -> ShownLines {
    ShownLines {
        shown,
        path: path.into(),
        lines: lines.try_into().unwrap(),
        shown_id: None,
        origin: OriginOptions {
            ignore_whitespace: false,
        },
    }
}

pub(super) fn pressed(dir: &Path, query: &ShownLines) -> (Vec<ShownStep>, Vec<ShownStart>) {
    match press_of(dir, query).unwrap() {
        HistoryPress::Pressed { steps, starts, .. } => (steps, starts),
        HistoryPress::Refused { reason } => panic!("refused: {reason:?}"),
    }
}

pub(super) fn changes(steps: &[ShownStep]) -> Vec<UncommittedChange> {
    steps.iter().map(|step| step.change).collect()
}

pub(super) fn start(commit: Oid, path: &str, lines: Option<RangeInclusive<u32>>) -> ShownStart {
    ShownStart::from(PressStart {
        start: HistoryStart::new(commit, path),
        lines: lines.map(|lines| lines.try_into().unwrap()),
    })
}
