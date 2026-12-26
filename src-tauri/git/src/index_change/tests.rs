mod index_edits;

use std::cell::Cell;

use git2::Repository;

use super::change_index;
use crate::test_repo::{commit_files, fixture, stage};
use index_edits::{put, stage_in_the_same_tick, staged};

#[test]
fn keeps_what_another_git_stages_meanwhile_at_the_same_size_and_time() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("one\n")), ("b.txt", Some("one\n"))]);
    stage(&repo, &[("a.txt", "two\n")]);
    let other_git = Repository::open(repo.path()).unwrap();
    let other_git_ran = Cell::new(false);

    change_index(&repo, |index| {
        if !other_git_ran.replace(true) {
            stage_in_the_same_tick(&other_git, &[("a.txt", "six\n")]);
        }
        put(&repo, index, "b.txt", "two\n")
    })
    .unwrap();

    assert_eq!(
        [staged(&repo, "a.txt"), staged(&repo, "b.txt")],
        ["six\n", "two\n"]
    );
}
