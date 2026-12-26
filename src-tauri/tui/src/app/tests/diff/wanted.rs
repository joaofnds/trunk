use trunk_git::commit_id::CommitId;
use trunk_git::git_path::GitPath;

use crate::detail::Changeset;

pub(super) fn wanted_diff(digit: char, path: &str) -> (Changeset, GitPath) {
    (Changeset::Commit(CommitId::repeating(digit)), path.into())
}
