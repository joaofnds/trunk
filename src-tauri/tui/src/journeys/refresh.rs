//! Journeys where the repository changes under the app, as it does when someone edits,
//! commits or checks out in the next pane, and the app refreshes.

mod arrivals;
mod notices;
mod selection_gone;
mod selection_kept;

use trunk_git::test_repo::stage;

use crate::journeys::session::Session;
use crate::journeys::two_files::two_files_changed;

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
fn an_index_another_git_wrote_is_read_again_when_the_watch_tells_of_it() {
    let dir = two_files_changed();
    std::fs::write(dir.path().join("b.txt"), "edited\n").unwrap();
    let mut session = Session::open(dir, 150, 30);
    stage(&session.repo, &[("b.txt", "edited\n")]);

    session.index_changes();

    assert!(session.shows("Staged files  1"), "{}", session.dump());
}
