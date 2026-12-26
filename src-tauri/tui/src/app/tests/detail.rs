use trunk_git::commit_id::CommitId;
use trunk_git::git_path::GitPath;
use trunk_git::refs::Refs;

use crate::app::tests::apps::{app, commit, commit_c, file, files_app, unread, wip, wip_app};
use crate::app::{Action, App, Motion};
use crate::detail::{Changeset, Group, Selection};

fn selected_file_of(app: &App) -> Option<(Changeset, GitPath)> {
    app.detail
        .selected()
        .map(|listed| (listed.changeset, listed.file.path.clone()))
}

#[test]
fn the_selected_commit_wants_its_detail_until_it_is_shown() {
    let mut app = app();

    let wanted = app.detail_wanted();
    app.show_detail(Selection::Commit(CommitId::repeating('c')), Err(unread()));
    let after_showing = app.detail_wanted();
    app.apply(Action::Move(Motion::Down), 10);

    assert_eq!(wanted, Some(Selection::Commit(CommitId::repeating('c'))));
    assert_eq!(after_showing, None);
    assert_eq!(
        app.detail_wanted(),
        Some(Selection::Commit(CommitId::repeating('b')))
    );
}

#[test]
fn the_wip_row_wants_the_uncommitted_changes() {
    let commits = vec![commit('a', &[])];
    let app = App::new("repo".to_owned(), &Refs::default(), commits, true);

    assert_eq!(app.detail_wanted(), Some(Selection::Wip));
}

#[test]
fn a_hidden_detail_pane_wants_nothing_read() {
    let mut app = app();

    app.apply(Action::ToggleDetail, 10);

    assert_eq!(app.detail_wanted(), None);
}

#[test]
fn an_empty_history_wants_nothing_read() {
    let app = App::new("repo".to_owned(), &Refs::default(), Vec::new(), false);

    assert_eq!(app.detail_wanted(), None);
}

#[test]
fn the_detail_shown_is_the_one_read_for_the_selection() {
    let mut app = app();
    let read = Ok(commit_c(vec![file("one")]));

    app.show_detail(Selection::Commit(CommitId::repeating('c')), read.clone());

    assert_eq!(app.detail.read(), Some(&read));
}

#[test]
fn the_wip_read_again_keeps_the_selected_file_on_its_side() {
    let mut app = wip_app();
    app.show_detail(Selection::Wip, Ok(wip(&["a"], &["a"])));
    app.apply(Action::NextPane, 10);
    app.apply(Action::Move(Motion::Down), 10);

    app.show_detail(Selection::Wip, Ok(wip(&["b", "a"], &["a"])));

    assert_eq!(
        selected_file_of(&app),
        Some((Changeset::Uncommitted(Group::Staged), "a".into()))
    );
}

#[test]
fn the_wip_read_again_closes_the_diff_of_a_file_no_longer_on_its_side() {
    let mut app = wip_app();
    app.show_detail(Selection::Wip, Ok(wip(&["a"], &[])));
    app.apply(Action::NextPane, 10);
    app.apply(Action::Open, 10);

    app.show_detail(Selection::Wip, Ok(wip(&[], &["a"])));

    assert!(!app.diff_shown());
}

#[test]
fn keys_in_the_focused_detail_pane_move_among_its_files_and_leave_the_selection() {
    let mut app = files_app();

    app.apply(Action::Move(Motion::PageDown), 4);
    let paged = app.detail.file();
    app.apply(Action::Move(Motion::Up), 4);

    assert_eq!((paged, app.detail.file(), app.graph.row()), (2, 1, 0));
}

#[test]
fn a_new_detail_starts_at_its_top_and_its_first_file() {
    let mut app = files_app();
    app.detail.show_selection(Some(9), 7);
    app.apply(Action::Move(Motion::Down), 4);

    app.show_detail(Selection::Commit(CommitId::repeating('b')), Err(unread()));

    assert_eq!((app.detail.offset(), app.detail.file()), (0, 0));
}

#[test]
fn returning_to_the_first_file_scrolls_the_detail_back_to_its_top() {
    let mut app = files_app();
    app.apply(Action::Move(Motion::Down), 4);
    app.detail.show_selection(Some(9), 7);

    app.apply(Action::Move(Motion::Up), 4);

    assert_eq!(app.detail.offset(), 0);
}
