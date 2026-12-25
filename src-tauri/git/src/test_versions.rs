use std::ops::RangeInclusive;

use crate::commit_id::CommitId;
use crate::history_start::HistoryStart;
use crate::line_origin::{
    OriginOptions, StartVersion, UncommittedChange, UncommittedVersion, Version,
};
use crate::line_span::LineSpan;

pub(crate) const HEAD: &str = "1111111111111111111111111111111111111111";
pub(crate) const MERGE_HEAD: &str = "2222222222222222222222222222222222222222";
pub(crate) const EXACT: OriginOptions = OriginOptions {
    ignore_whitespace: false,
};
pub(crate) const IGNORING_WHITESPACE: OriginOptions = OriginOptions {
    ignore_whitespace: true,
};

pub(crate) fn span(lines: RangeInclusive<u32>) -> LineSpan {
    LineSpan::try_from(lines).unwrap()
}

pub(crate) fn start(commit: &str, text: &str) -> Version {
    Version::Start(StartVersion {
        start: start_at(commit),
        text: text.as_bytes().to_vec(),
    })
}

pub(crate) fn start_at(commit: &str) -> HistoryStart {
    HistoryStart::new(commit.parse::<CommitId>().unwrap(), "f")
}

pub(crate) fn head(text: &str) -> Version {
    start(HEAD, text)
}

pub(crate) fn merge_head(text: &str) -> Version {
    start(MERGE_HEAD, text)
}

pub(crate) fn uncommitted(change: UncommittedChange, text: &str, below: Vec<Version>) -> Version {
    Version::Uncommitted(UncommittedVersion {
        text: text.as_bytes().to_vec(),
        change,
        below,
    })
}

pub(crate) fn index(text: &str, below: Vec<Version>) -> Version {
    uncommitted(UncommittedChange::Staged, text, below)
}

pub(crate) fn working_tree(text: &str, below: Vec<Version>) -> Version {
    uncommitted(UncommittedChange::Unstaged, text, below)
}
