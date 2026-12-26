use super::session_id::SessionId;
use crate::repo_path::RepoPath;

/// Work started while a repository is open says nothing about it once it closes, even when
/// the same path opens again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RepoSession<'a> {
    pub path: &'a RepoPath,
    pub id: SessionId,
}
