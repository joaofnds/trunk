use std::path::Path;

use crate::remote_ops::RemoteTarget;
use crate::repo_path::RepoPath;
use crate::repo_path::fixture::REPO;

pub(super) fn repo() -> RemoteTarget<'static> {
    worktree(&REPO, "/shared.git")
}

pub(super) fn worktree<'a>(path: &'a RepoPath, common: &'a str) -> RemoteTarget<'a> {
    RemoteTarget {
        path,
        common: Path::new(common),
    }
}
