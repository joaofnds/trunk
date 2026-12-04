//! Journeys where the repository changes under the app, as it does when someone edits,
//! commits or checks out in the next pane, and the app refreshes.

use super::{Session, two_files_changed};
use crate::app::Row;
use crate::fixture::fixture;

#[test]
fn a_file_edited_in_a_clean_worktree_brings_the_wip_row() {
    let mut session = Session::open(two_files_changed(), 150, 30);

    session.write("b.txt", "beta\ngamma\ndelta\n");
    session.refresh();

    assert!(matches!(session.app.row(0), Row::Wip), "{}", session.dump());
}

#[test]
fn the_selected_commit_stays_selected_when_the_wip_row_appears_above_it() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.press("j");

    session.write("b.txt", "beta\ngamma\ndelta\n");
    session.refresh();

    assert!(
        session.app.graph_row == 2 && session.shows("first"),
        "row {}\n{}",
        session.app.graph_row,
        session.dump()
    );
}

#[test]
fn a_commit_made_elsewhere_shows_at_the_top_of_the_graph() {
    let mut session = Session::open(two_files_changed(), 150, 30);

    session.commit(&[("c.txt", Some("new\n"))], "third: add c");
    session.refresh();

    assert!(session.shows("third: add c"), "{}", session.dump());
}

#[test]
fn the_open_diff_shows_the_files_new_contents_where_it_was_scrolled() {
    let mut session = Session::open(two_files_changed(), 150, 12);
    session.write(
        "a.txt",
        &lines_with(&[(2, "EDITED TWO"), (20, "EDITED TWENTY")]),
    );
    session.refresh();
    session.press("k<enter><enter>jj");

    session.write(
        "a.txt",
        &lines_with(&[(2, "EDITED AGAIN"), (20, "EDITED TWENTY")]),
    );
    session.refresh();

    assert!(
        session.rows()[3].contains("EDITED AGAIN") && session.app.diff_offset == 2,
        "offset {}\n{}",
        session.app.diff_offset,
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
fn a_selected_commit_that_is_gone_leaves_the_selection_on_its_row() {
    let (dir, repo) = fixture();
    crate::fixture::commit_files(&repo, &[("a.txt", Some("1\n"))], "one");
    crate::fixture::commit_files(&repo, &[("a.txt", Some("2\n"))], "two");
    crate::fixture::commit_files(&repo, &[("a.txt", Some("3\n"))], "three");
    let mut session = Session::open(dir, 150, 30);
    session.press("j");

    session.reset_to("HEAD~2");
    session.refresh();

    assert!(
        session.app.graph_row == 1 && session.shows("one"),
        "row {}\n{}",
        session.app.graph_row,
        session.dump()
    );
}

#[test]
fn a_branch_made_elsewhere_shows_in_the_sidebar_and_its_selection_holds() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.press("h");
    session.branch("aaa-first");

    session.refresh();

    assert!(
        session.shows("aaa-first") && session.app.sidebar_row == 2,
        "row {}\n{}",
        session.app.sidebar_row,
        session.dump()
    );
}

/// `a.txt` as [`two_files_changed`] commits it, its numbered lines replaced as `edits` say.
fn lines_with(edits: &[(usize, &str)]) -> String {
    let mut lines: Vec<String> = (1..=30).map(|n| format!("line {n}\n")).collect();
    lines[1] = "LINE TWO\n".to_owned();
    lines[19] = "LINE TWENTY\n".to_owned();
    for &(number, text) in edits {
        lines[number - 1] = format!("{text}\n");
    }

    lines.concat()
}
