use crate::repo_path::RepoPath;
use crate::state::{PublishedGraphs, SessionId};

/// Work started while a repository is open says nothing about it once it closes, even when
/// the same path opens again.
#[derive(Clone, Copy)]
pub(super) struct Session<'a> {
    pub(super) cache: &'a PublishedGraphs,
    pub(super) path: &'a RepoPath,
    pub(super) id: SessionId,
}

impl Session<'_> {
    pub(super) fn is_open(&self) -> bool {
        self.cache.session_id(self.path) == Some(self.id)
    }
}
