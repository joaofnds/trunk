use git2::Repository;
use trunk_git::test_repo::{by, commit_files_as};

pub(super) fn mia_then_leo(repo: &Repository) {
    commit_files_as(
        repo,
        &[("a.txt", Some("one\ntwo\n"))],
        &by("Mia", 100),
        "One",
    );
    commit_files_as(
        repo,
        &[("a.txt", Some("one\ntwo\nthree\n"))],
        &by("Leo", 200),
        "Three",
    );
}
