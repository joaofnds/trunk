//! What the footer says when the app cannot follow or read the repository.

use crate::journeys::session::Session;
use crate::journeys::two_files::two_files_changed;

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
