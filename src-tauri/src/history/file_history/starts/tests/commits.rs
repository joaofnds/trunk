use git2::{Oid, Repository};
use trunk_git::test_repo::{by, commit_files_as, head_commit};

pub(super) fn next(repo: &Repository, files: &[(&str, Option<&str>)]) -> Oid {
    let after = repo.head().ok().map_or(100, |head| {
        head.peel_to_commit().unwrap().time().seconds() + 1
    });
    commit_files_as(repo, files, &by("Mia", after), "Next");

    head_commit(repo)
}
