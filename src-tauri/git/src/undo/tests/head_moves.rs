use git2::{Oid, Repository};

use crate::commit_id::CommitId;
use crate::test_repo::{by, commit_beside, head_commit};

pub(super) fn move_head(repo: &Repository, to: Oid, action: &str) {
    repo.head().unwrap().set_target(to, action).unwrap();
}

/// Logs `action` as git does for one that leaves HEAD where it is, which libgit2 skips.
pub(super) fn stay_in_place(repo: &Repository, action: &str) {
    let mut log = repo.reflog("HEAD").unwrap();
    let head = repo.find_commit(head_commit(repo)).unwrap();
    log.append(head.id(), &head.author(), Some(action)).unwrap();
    log.write().unwrap();
}

pub(super) fn loose_commit(repo: &Repository, parents: &[Oid]) -> CommitId {
    commit_beside(repo, parents, &[], &by("Mia", 100), "loose").into()
}
