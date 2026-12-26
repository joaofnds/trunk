use trunk_git::commit_id::CommitId;

use crate::app::App;
use crate::app::tests::apps::{
    app, commit, commit_c, file, main_at_c, two_hunks_app, unread, unstaged_diff_app, wip, wip_app,
};
use crate::detail::{Changeset, Group, Selection};

fn commit_c_selected() -> Selection {
    Selection::Commit(CommitId::repeating('c'))
}

fn refresh(app: &mut App, worktree_dirty: bool) {
    let (refs, commits) = main_at_c();

    app.reload(&refs, commits, worktree_dirty);
}

#[test]
fn leaves_a_commits_detail_standing() {
    let mut app = app();
    app.show_detail(commit_c_selected(), Ok(commit_c(vec![file("one")])));

    refresh(&mut app, false);

    assert_eq!(app.detail_wanted(), None);
}

#[test]
fn leaves_a_commits_diff_standing() {
    let mut app = two_hunks_app();

    refresh(&mut app, false);

    assert_eq!(app.diff_wanted(), None);
}

#[test]
fn wants_the_detail_of_a_commit_with_other_parents() {
    let mut app = app();
    app.show_detail(commit_c_selected(), Ok(commit_c(vec![file("one")])));
    let (refs, _) = main_at_c();

    app.reload(&refs, vec![commit('c', &['b', 'a'])], false);

    assert_eq!(app.detail_wanted(), Some(commit_c_selected()));
}

#[test]
fn wants_a_commits_detail_that_did_not_read() {
    let mut app = app();
    app.show_detail(commit_c_selected(), Err(unread()));

    refresh(&mut app, false);

    assert_eq!(app.detail_wanted(), Some(commit_c_selected()));
}

#[test]
fn wants_the_uncommitted_changes() {
    let mut app = wip_app();
    app.show_detail(Selection::Wip, Ok(wip(&["a"], &[])));

    refresh(&mut app, true);

    assert_eq!(app.detail_wanted(), Some(Selection::Wip));
}

#[test]
fn wants_the_diff_of_an_uncommitted_file() {
    let mut app = unstaged_diff_app();

    refresh(&mut app, true);

    assert_eq!(
        app.diff_wanted(),
        Some((Changeset::Uncommitted(Group::Unstaged), "a".into()))
    );
}
