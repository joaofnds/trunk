mod refreshes;

use crate::app::History;
use crate::app::tests::apps::{
    app, commit, commit_c, file, main_at_c, two_hunks_app, unread, unstaged_diff_app, wip, wip_app,
};
use crate::detail::{Changeset, Group, Selection};
use refreshes::{commit_c_selected, refresh_a_clean_worktree, refresh_a_dirty_worktree};

#[test]
fn leaves_a_commits_detail_standing() {
    let mut app = app();
    app.show_detail(commit_c_selected(), Ok(commit_c(vec![file("one")])));

    refresh_a_clean_worktree(&mut app);

    assert_eq!(app.detail_wanted(), None);
}

#[test]
fn leaves_a_commits_diff_standing() {
    let mut app = two_hunks_app();

    refresh_a_clean_worktree(&mut app);

    assert_eq!(app.diff_wanted(), None);
}

#[test]
fn wants_the_detail_of_a_commit_with_other_parents() {
    let mut app = app();
    app.show_detail(commit_c_selected(), Ok(commit_c(vec![file("one")])));

    app.reload(History {
        commits: vec![commit('c', &['b', 'a'])],
        ..main_at_c()
    });

    assert_eq!(app.detail_wanted(), Some(commit_c_selected()));
}

#[test]
fn wants_a_commits_detail_that_did_not_read() {
    let mut app = app();
    app.show_detail(commit_c_selected(), Err(unread()));

    refresh_a_clean_worktree(&mut app);

    assert_eq!(app.detail_wanted(), Some(commit_c_selected()));
}

#[test]
fn wants_the_uncommitted_changes() {
    let mut app = wip_app();
    app.show_detail(Selection::Wip, Ok(wip(&["a"], &[])));

    refresh_a_dirty_worktree(&mut app);

    assert_eq!(app.detail_wanted(), Some(Selection::Wip));
}

#[test]
fn wants_the_diff_of_an_uncommitted_file() {
    let mut app = unstaged_diff_app();

    refresh_a_dirty_worktree(&mut app);

    assert_eq!(
        app.diff_wanted(),
        Some((Changeset::Uncommitted(Group::Unstaged), "a".into()))
    );
}
