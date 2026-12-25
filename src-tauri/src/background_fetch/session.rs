use crate::repo_path::RepoPath;
use crate::state::CommitCache;

/// The time a repository stays open under one path. Work started in it says nothing about
/// the repository once it closes, even when the same path opens again.
#[derive(Clone, Copy)]
pub(super) struct Session<'a> {
    pub(super) cache: &'a CommitCache,
    pub(super) path: &'a RepoPath,
    pub(super) id: u64,
}

impl Session<'_> {
    pub(super) fn is_open(&self) -> bool {
        self.cache.session_id(self.path) == Some(self.id)
    }
}
