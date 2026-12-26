use trunk_git::commit_id::CommitId;
use trunk_git::git_path::GitPath;
use trunk_git::status::WorkingTree;

use crate::app::tests::apps::{app, files_app, two_hunks, two_hunks_app};
use crate::app::{Action, Focus, Motion};
use crate::detail::{Changeset, Detail, Selection};
use crate::diff::FileDiff;

fn wanted_diff(digit: char, path: &str) -> (Changeset, GitPath) {
    (Changeset::Commit(CommitId::repeating(digit)), path.into())
}

#[test]
fn opening_a_file_shows_its_diff_in_the_graphs_place_and_focuses_it() {
    let mut app = files_app();
    app.apply(Action::Move(Motion::Down), 10);

    app.apply(Action::Open, 10);

    assert!(app.diff_shown());
    assert_eq!(app.focus(), Focus::Diff);
    assert_eq!(app.diff_wanted(), Some(wanted_diff('c', "two")));
}

#[test]
fn a_detail_with_no_files_opens_no_diff() {
    let mut app = app();
    app.show_detail(
        Selection::Commit(CommitId::repeating('c')),
        Ok(Detail::Uncommitted(WorkingTree::default())),
    );
    app.apply(Action::NextPane, 10);

    app.apply(Action::Open, 10);

    assert!(!app.diff_shown());
    assert_eq!(app.focus(), Focus::Detail);
}

#[test]
fn the_file_wants_its_diff_until_it_is_shown() {
    let mut app = files_app();
    app.apply(Action::Open, 10);

    app.show_diff(
        Changeset::Commit(CommitId::repeating('c')),
        "one".into(),
        Ok(FileDiff::default()),
    );

    assert_eq!(app.diff_wanted(), None);
    assert_eq!(app.diff.read(), Some(&Ok(FileDiff::default())));
}

#[test]
fn moving_among_the_files_with_the_diff_open_wants_the_next_files_diff() {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.show_diff(
        Changeset::Commit(CommitId::repeating('c')),
        "one".into(),
        Ok(FileDiff::default()),
    );
    app.apply(Action::NextPane, 10);

    app.apply(Action::Move(Motion::Down), 10);

    assert_eq!(app.diff_wanted(), Some(wanted_diff('c', "two")));
}

#[test]
fn keys_in_the_focused_diff_move_its_cursor_and_a_new_diff_starts_with_it_on_top() {
    let mut app = two_hunks_app();

    app.apply(Action::Move(Motion::PageDown), 4);
    app.apply(Action::Move(Motion::Down), 4);
    let moved = app.diff.row();
    app.show_diff(
        Changeset::Commit(CommitId::repeating('c')),
        "two".into(),
        Ok(two_hunks()),
    );

    assert_eq!((moved, app.diff.row()), (5, 0));
}

#[test]
fn the_diffs_cursor_stops_on_its_last_line() {
    let mut app = two_hunks_app();

    app.apply(Action::Move(Motion::PageDown), 100);

    assert_eq!(app.diff.row(), 6);
}

#[test]
fn the_same_diff_read_again_shorter_keeps_the_cursor_on_its_last_line() {
    let mut app = two_hunks_app();
    app.apply(Action::Move(Motion::Bottom), 10);
    let mut shorter = two_hunks();
    shorter.hunks.pop();

    app.show_diff(
        Changeset::Commit(CommitId::repeating('c')),
        "one".into(),
        Ok(shorter),
    );

    assert_eq!(app.diff.row(), 3);
}

#[test]
fn the_next_file_opens_in_the_diff_without_leaving_it() {
    let mut app = files_app();
    app.apply(Action::Open, 10);

    app.apply(Action::NextFile, 10);

    assert_eq!(
        (app.focus(), app.diff_wanted()),
        (Focus::Diff, Some(wanted_diff('c', "two")))
    );
}

#[test]
fn the_previous_file_stops_at_the_first() {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.apply(Action::NextFile, 10);

    app.apply(Action::PreviousFile, 10);
    app.apply(Action::PreviousFile, 10);

    assert_eq!(app.detail.file(), 0);
}

#[test]
fn the_next_file_stops_at_the_last() {
    let mut app = files_app();

    for _ in 0..5 {
        app.apply(Action::NextFile, 10);
    }

    assert_eq!(app.detail.file(), 2);
}

#[test]
fn the_next_hunk_scrolls_its_header_to_the_top_and_the_last_stays() {
    let mut app = two_hunks_app();

    let mut offsets = Vec::new();
    for _ in 0..2 {
        app.apply(Action::NextHunk, 10);
        offsets.push(app.diff.offset());
    }

    assert_eq!(offsets, [4, 4]);
}

#[test]
fn the_previous_hunk_from_inside_one_returns_to_its_header() {
    let mut app = two_hunks_app();
    app.apply(Action::Move(Motion::Down), 10);
    app.apply(Action::Move(Motion::Down), 10);

    app.apply(Action::PreviousHunk, 10);

    assert_eq!(app.diff.offset(), 0);
}

#[test]
fn the_previous_hunk_from_inside_a_later_hunk_returns_to_its_header() {
    let mut app = two_hunks_app();
    app.apply(Action::NextHunk, 10);
    app.apply(Action::Move(Motion::Down), 10);

    app.apply(Action::PreviousHunk, 10);

    assert_eq!(app.diff.row(), 4);
}

#[test]
fn the_previous_hunk_from_a_hunks_header_goes_to_the_hunk_before() {
    let mut app = two_hunks_app();
    app.apply(Action::NextHunk, 10);

    app.apply(Action::PreviousHunk, 10);

    assert_eq!(app.diff.offset(), 0);
}
