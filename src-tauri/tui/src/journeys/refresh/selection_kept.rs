//! What stays selected, and where, as the repository changes around it.

use trunk_git::test_repo::fixture;

use crate::app::Entry;
use crate::journeys::session::Session;
use crate::journeys::two_files::{lines_with, two_files_changed};

#[test]
fn the_selected_commit_stays_selected_when_the_wip_row_appears_above_it() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.press("j");
    let selected = session.selected_commit();

    session.write("b.txt", "beta\ngamma\ndelta\n");
    session.refresh();

    assert_eq!(
        (session.app.graph.row(), session.selected_commit()),
        (2, selected),
        "{}",
        session.dump()
    );
}

#[test]
fn the_selected_file_stays_selected_across_a_refresh() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.write("a.txt", &lines_with(&[(2, "EDITED")]));
    session.write("b.txt", "beta\ngamma\ndelta\n");
    session.refresh();
    session.press("k<enter>j<enter>");

    session.write("b.txt", "beta\ngamma\ndelta\nepsilon\n");
    session.refresh();

    assert!(
        session.shows(" 2/2 ") && session.shows("epsilon"),
        "{}",
        session.dump()
    );
}

/// The app open on forty commits, "commit 00" to "commit 39", in a terminal that shows a
/// few of them, scrolled down with "commit 20" selected a line above the view's bottom.
fn scrolled_among_forty_commits() -> Session {
    let (dir, repo) = fixture();
    for number in 0..40 {
        let contents = format!("{number}\n");
        let message = format!("commit {number:02}");
        crate::fixture::commit_files(&repo, &[("a.txt", Some(&contents))], &message);
    }
    let mut session = Session::open(dir, 150, 12);
    session.press(&"j".repeat(20));
    session.press("k");

    session
}

#[test]
fn the_selected_commit_keeps_its_line_on_screen_when_commits_arrive_above_it() {
    let mut session = scrolled_among_forty_commits();
    let line = session.line_of("commit 20");

    session.commit(&[("a.txt", Some("40\n"))], "commit 40");
    session.commit(&[("a.txt", Some("41\n"))], "commit 41");
    session.commit(&[("a.txt", Some("42\n"))], "commit 42");
    session.refresh();

    assert_eq!(session.line_of("commit 20"), line, "{}", session.dump());
}

#[test]
fn the_selected_ref_keeps_its_line_on_screen_when_a_branch_arrives_above_it() {
    let mut session = Session::open(two_files_changed(), 150, 12);
    for number in 10..40 {
        session.branch(&format!("topic-{number}"));
    }
    session.refresh();
    session.press(&format!("h{}k", "j".repeat(20)));
    let line = session.line_of("topic-28");

    session.branch("topic-00");
    session.refresh();

    assert_eq!(session.line_of("topic-28"), line, "{}", session.dump());
}

#[test]
fn a_branch_made_elsewhere_shows_in_the_sidebar_and_its_selection_holds() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.press("h");
    let selected = session.selected_ref().unwrap();
    session.branch("aaa-first");

    session.refresh();

    assert!(
        session.shows("aaa-first") && session.selected_ref() == Some(selected),
        "{}",
        session.dump()
    );
}

#[test]
fn a_selected_remote_branch_stays_selected_beside_another_remotes_branch_of_its_name() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.remote_branch("origin", "main");
    session.remote_branch("upstream", "main");
    session.refresh();
    session.press("hjj");

    session.refresh();

    assert_eq!(
        session.selected_ref().as_deref(),
        Some("refs/remotes/upstream/main"),
        "{}",
        session.dump()
    );
}

#[test]
fn a_selected_stash_stays_selected_when_a_newer_stash_moves_it_down_the_list() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.stash("b.txt", "older");
    session.refresh();
    session.press("hj");

    session.stash("b.txt", "newer");
    session.refresh();

    assert!(
        matches!(
            &session.app.sidebar.entries()[session.app.sidebar.row()],
            Entry::Ref { label, .. } if label.ends_with("older")
        ),
        "row {}\n{}",
        session.app.sidebar.row(),
        session.dump()
    );
}
