use std::fs;

use git2::Repository;

use crate::graph::capture;
use crate::test_repo::{by, commit_files, fixture, keep_an_unreadable_git_file, stage};

/// The graph would otherwise look like that of a repository with no stash.
#[test]
fn a_stash_list_that_will_not_read_fails_the_capture() {
    let (_directory, mut repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    stage(&repo, &[("a", "2\n")]);
    repo.stash_save(&by("T", 0), "stashed", None).unwrap();
    fs::remove_file(repo.path().join("logs/refs/stash")).unwrap();
    keep_an_unreadable_git_file(&repo, "logs/refs/stash");
    let mut reopened = Repository::open(repo.path()).unwrap();

    let captured = capture(&mut reopened);

    assert!(captured.is_err());
}
