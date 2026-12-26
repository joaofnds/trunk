use git2::{Oid, Repository};

use crate::history_start::HistoryStart;
use crate::shown_file::ShownFile;
use crate::shown_file::starts::below::commits_below;

pub(super) fn below(repo: &Repository, shown: ShownFile, path: &str) -> Vec<HistoryStart> {
    commits_below(repo, shown, &path.into()).unwrap()
}

pub(super) fn at(commit: Oid, path: &[u8]) -> HistoryStart {
    HistoryStart::new(commit, path)
}
