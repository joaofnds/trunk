//! Journeys through the working tree's changes, staged and not.

use std::fs;

use git2::Repository;

use super::{Session, two_files_changed};
use crate::fixture::stage;

/// The app open on [`two_files_changed`] with `a.txt`'s first line staged as "first
/// staged", then changed again in the working tree to "then edited".
fn changed_on_both_sides() -> Session {
    let dir = two_files_changed();
    let repo = Repository::open(dir.path()).unwrap();
    let lines = fs::read_to_string(dir.path().join("a.txt")).unwrap();
    stage(
        &repo,
        &[("a.txt", &lines.replace("line 1\n", "first staged\n"))],
    );
    fs::write(
        dir.path().join("a.txt"),
        lines.replace("line 1\n", "then edited\n"),
    )
    .unwrap();

    Session::open(dir, 150, 30)
}

#[test]
fn the_first_file_of_the_wip_row_opens_its_unstaged_diff() {
    let mut session = changed_on_both_sides();

    session.press("<enter><enter>");

    assert!(
        session.shows("then edited") && session.shows(" 1/2 "),
        "{}",
        session.dump()
    );
}

#[test]
fn a_file_below_the_unstaged_ones_opens_its_staged_diff() {
    let mut session = changed_on_both_sides();

    session.press("<enter>j<enter>");

    assert!(
        session.shows("first staged") && !session.shows("then edited") && session.shows(" 2/2 "),
        "{}",
        session.dump()
    );
}
