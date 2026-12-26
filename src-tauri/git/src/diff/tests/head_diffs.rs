use crate::diff::{DiffRequestOptions, commit_diff};

pub(super) fn head_diff(repo: &git2::Repository) -> git2::Diff<'_> {
    let commit = repo.head().unwrap().peel_to_commit().unwrap();

    commit_diff(repo, &commit, &DiffRequestOptions::default()).unwrap()
}
