//! Where the selection goes when what it was on is gone.

use trunk_git::test_repo::fixture;

use crate::app::{Focus, Row};
use crate::journeys::session::Session;
use crate::journeys::two_files::{lines_with, two_files_changed};

#[test]
fn a_file_no_longer_changed_closes_its_diff_to_the_file_list() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.write("a.txt", &lines_with(&[(2, "EDITED")]));
    session.write("b.txt", "beta\ngamma\ndelta\n");
    session.refresh();
    session.press("k<enter>j<enter>");

    session.write("b.txt", "beta\ngamma\n");
    session.refresh();

    assert!(
        !session.shows(" DIFF") && session.footer().starts_with(" ? keys   j/k file"),
        "{}",
        session.dump()
    );
}

#[test]
fn a_file_no_longer_changed_closes_its_diff_to_the_graph_while_the_files_are_hidden() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.write("a.txt", &lines_with(&[(2, "EDITED")]));
    session.write("b.txt", "beta\ngamma\ndelta\n");
    session.refresh();
    session.press("k<enter>j<enter>");
    session.press("]");

    session.write("b.txt", "beta\ngamma\n");
    session.refresh();

    assert_eq!(
        (session.app.diff_shown(), session.app.focus()),
        (false, Focus::Graph),
        "{}",
        session.dump()
    );
}

#[test]
fn a_wip_row_committed_elsewhere_closes_its_open_diff_to_the_file_list() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    let a_edited = lines_with(&[(2, "EDITED")]);
    session.write("a.txt", &a_edited);
    session.write("b.txt", "beta\ngamma\ndelta\n");
    session.refresh();
    session.press("k<enter>j<enter>");

    session.commit(
        &[
            ("a.txt", Some(&a_edited)),
            ("b.txt", Some("beta\ngamma\ndelta\n")),
        ],
        "third: commit both edits",
    );
    session.refresh();

    assert!(
        !session.shows(" DIFF") && session.footer().starts_with(" ? keys   j/k file"),
        "{}",
        session.dump()
    );
}

#[test]
fn a_selected_commit_that_is_gone_leaves_the_selection_at_its_place_among_the_commits() {
    let (dir, repo) = fixture();
    crate::fixture::commit_files(&repo, &[("a.txt", Some("1\n"))], "one");
    crate::fixture::commit_files(&repo, &[("a.txt", Some("2\n"))], "two");
    crate::fixture::commit_files(&repo, &[("a.txt", Some("3\n"))], "three");
    let mut session = Session::open(dir, 150, 30);
    session.press("j");

    session.reset_to("HEAD~2");
    session.refresh();

    assert_eq!(
        (
            session.app.graph.row(),
            session.selected_commit().as_deref()
        ),
        (1, Some("one")),
        "{}",
        session.dump()
    );
}

#[test]
fn a_selected_commit_that_is_gone_keeps_its_place_among_the_commits_below_a_new_wip_row() {
    let (dir, repo) = fixture();
    for message in ["one", "two", "three", "four"] {
        crate::fixture::commit_files(&repo, &[("a.txt", Some(message))], message);
    }
    let mut session = Session::open(dir, 150, 30);
    session.press("j");

    session.reset_to("HEAD~2");
    session.refresh();

    assert!(
        session.app.graph.row() == 2
            && matches!(session.app.graph.row_at(2), Row::Commit(commit) if commit.summary == "one"),
        "row {}\n{}",
        session.app.graph.row(),
        session.dump()
    );
}

#[test]
fn an_amend_that_cleans_the_worktree_selects_the_amended_commit() {
    let (dir, repo) = fixture();
    crate::fixture::commit_files(&repo, &[("a.txt", Some("1\n"))], "one");
    crate::fixture::commit_files(&repo, &[("a.txt", Some("2\n"))], "two");
    let mut session = Session::open(dir, 150, 30);
    session.write("a.txt", "2 and more\n");
    session.refresh();

    session.amend(&[("a.txt", Some("2 and more\n"))], "two, amended");
    session.refresh();

    assert!(
        session.app.graph.row() == 0 && session.shows("two, amended"),
        "row {}\n{}",
        session.app.graph.row(),
        session.dump()
    );
}

#[test]
fn a_selected_wip_row_that_is_gone_leaves_the_selection_on_the_first_commit() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.write("b.txt", "beta\ngamma\ndelta\n");
    session.refresh();

    session.write("b.txt", "beta\ngamma\n");
    session.refresh();

    assert!(
        session.app.graph.row() == 0 && matches!(session.app.graph.row_at(0), Row::Commit(_)),
        "row {}\n{}",
        session.app.graph.row(),
        session.dump()
    );
}
