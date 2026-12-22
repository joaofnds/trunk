//! Journeys where the repository changes under the app, as it does when someone edits,
//! commits or checks out in the next pane, and the app refreshes.

use std::path::{Path, PathBuf};

use git2::Repository;
use trunk_git::test_repo::{fixture, stage};

use super::{Session, two_files_changed};
use crate::app::{Entry, Row};
use crate::detail::{Detail, Status};

#[test]
fn a_wake_for_the_next_minute_does_not_read_the_repository_again() {
    let mut session = Session::open(two_files_changed(), 150, 30);

    session.commit(&[("c.txt", Some("new\n"))], "third: add c");
    session.tick();

    assert!(!session.shows("third: add c"), "{}", session.dump());
}

#[test]
fn a_capital_r_in_the_wake_of_a_reported_change_leaves_no_read_for_the_next_wake() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.press_as_the_repository_changes("R");
    session.commit(&[("c.txt", Some("new\n"))], "third: add c");

    session.tick();

    assert!(!session.shows("third: add c"), "{}", session.dump());
}

#[test]
fn a_capital_r_reads_a_change_the_watch_did_not_report() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.commit(&[("c.txt", Some("new\n"))], "third: add c");

    session.press("R");

    assert!(session.shows("third: add c"), "{}", session.dump());
}

#[test]
fn keys_typed_ahead_after_a_capital_r_act_on_what_it_read() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.write("b.txt", "edited\n");

    session.type_ahead("Rk<enter>s");

    assert!(session.shows("Staged files  1"), "{}", session.dump());
}

#[test]
fn a_j_typed_ahead_after_a_capital_r_moves_among_the_files_it_read() {
    let dir = two_files_changed();
    std::fs::write(dir.path().join("a.txt"), "edited\n").unwrap();
    let mut session = Session::open(dir, 150, 30);
    session.press("<enter>");
    session.write("b.txt", "edited\n");

    session.type_ahead("Rjs");

    let staged = crate::detail::uncommitted(&session.repo).unwrap().staged;
    let paths: Vec<_> = staged.iter().map(|file| file.path.to_string()).collect();
    assert_eq!(paths, ["b.txt"], "{}", session.dump());
}

#[test]
fn a_watch_that_could_not_start_says_so_in_the_footer() {
    let mut session = Session::open(two_files_changed(), 150, 30);

    session.watch_fails("too many open files");

    assert!(
        session
            .footer()
            .starts_with(" not following changes: too many open files"),
        "{}",
        session.dump()
    );
}

#[test]
fn a_key_after_the_watch_could_not_start_brings_back_the_keys() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.watch_fails("too many open files");

    session.press("j");

    assert!(
        session.footer().starts_with(" ? keys "),
        "{}",
        session.dump()
    );
}

#[test]
fn changes_not_followed_stay_said_beside_the_commit_count() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.watch_fails("too many open files");

    session.press("j");

    assert!(
        session
            .footer()
            .trim_end()
            .ends_with("not following changes  2 commits"),
        "{}",
        session.dump()
    );
}

#[test]
fn an_index_another_git_wrote_is_read_again_when_the_watch_tells_of_it() {
    let dir = two_files_changed();
    std::fs::write(dir.path().join("b.txt"), "edited\n").unwrap();
    let mut session = Session::open(dir, 150, 30);
    stage(&session.repo, &[("b.txt", "edited\n")]);

    session.index_changes();

    assert!(session.shows("Staged files  1"), "{}", session.dump());
}

#[test]
fn a_file_edited_in_a_clean_worktree_brings_the_wip_row() {
    let mut session = Session::open(two_files_changed(), 150, 30);

    session.write("b.txt", "beta\ngamma\ndelta\n");
    session.refresh();

    assert!(
        matches!(session.app.graph.row_at(0), Row::Wip),
        "{}",
        session.dump()
    );
}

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
fn a_commit_made_elsewhere_shows_at_the_top_of_the_graph() {
    let mut session = Session::open(two_files_changed(), 150, 30);

    session.commit(&[("c.txt", Some("new\n"))], "third: add c");
    session.refresh();

    assert!(session.shows("third: add c"), "{}", session.dump());
}

#[test]
fn the_open_diff_shows_the_files_new_contents_with_its_cursor_and_scroll_kept() {
    let mut session = Session::open(two_files_changed(), 150, 12);
    session.write(
        "a.txt",
        &lines_with(&[(2, "EDITED TWO"), (20, "EDITED TWENTY")]),
    );
    session.refresh();
    session.press("k<enter><enter>}j");
    let place = (session.app.diff.row(), session.app.diff.offset);

    session.write(
        "a.txt",
        &lines_with(&[(2, "EDITED TWO"), (20, "EDITED AGAIN")]),
    );
    session.refresh();

    assert!(
        session.shows("EDITED AGAIN") && (session.app.diff.row(), session.app.diff.offset) == place,
        "{place:?}\n{}",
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

#[test]
fn a_deepened_shallow_clone_shows_the_parent_its_boundary_commit_gained() {
    let dir = two_files_changed();
    let shallow = make_shallow_at_head(dir.path());
    let mut session = Session::open(dir, 150, 30);

    std::fs::remove_file(shallow).unwrap();
    session.refresh();

    assert!(
        matches!(
            session.app.detail.read(),
            Some(Ok(Detail::Commit(_, changes)))
                if !changes.files.is_empty()
                    && changes.files.iter().all(|file| file.status == Status::Modified)
        ),
        "{:?}",
        session.app.detail.read()
    );
}

/// Makes the repository at `workdir` a shallow clone whose history begins at HEAD, as
/// `git clone --depth 1` does, and returns the file that records it.
fn make_shallow_at_head(workdir: &Path) -> PathBuf {
    let repo = Repository::open(workdir).unwrap();
    let head = repo.head().unwrap().target().unwrap();
    let shallow = repo.path().join("shallow");
    std::fs::write(&shallow, format!("{head}\n")).unwrap();

    shallow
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

#[test]
fn a_read_that_fails_says_so_in_the_footer() {
    let mut session = Session::open(two_files_changed(), 150, 30);

    session.hide_the_repository();
    session.refresh();

    assert!(
        session
            .footer()
            .starts_with(" could not read the repository: "),
        "{}",
        session.dump()
    );
}

#[test]
fn the_next_read_that_succeeds_takes_the_failures_notice_away() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.hide_the_repository();
    session.refresh();

    session.restore_the_repository();
    session.refresh();

    assert!(
        session.footer().starts_with(" ? keys"),
        "{}",
        session.dump()
    );
}

#[test]
fn a_read_that_succeeds_leaves_the_notice_that_changes_are_not_followed() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.watch_fails("too many open files");

    session.refresh();

    assert!(
        session.footer().starts_with(" not following changes: "),
        "{}",
        session.dump()
    );
}

#[test]
fn a_failed_read_put_right_brings_back_the_notice_that_changes_are_not_followed() {
    let mut session = Session::open(two_files_changed(), 150, 30);
    session.watch_fails("too many open files");
    session.hide_the_repository();
    session.refresh();

    session.restore_the_repository();
    session.refresh();

    assert!(
        session.footer().starts_with(" not following changes: "),
        "{}",
        session.dump()
    );
}
