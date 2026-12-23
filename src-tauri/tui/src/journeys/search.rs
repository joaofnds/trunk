//! Journeys through finding a commit in the graph.

use super::two_files::session;

#[test]
fn a_search_selects_the_commit_found_so_enter_opens_its_files() {
    let mut session = session();

    session.press("/FIRST<enter><enter><enter>");

    assert!(
        session.shows("line 1") && !session.shows("LINE TWO"),
        "{}",
        session.dump()
    );
}

#[test]
fn n_after_the_last_match_wraps_round_to_the_first() {
    let mut session = session();
    session.press("/i<enter>");

    session.press("n<enter><enter>");

    assert!(
        session.shows("LINE TWO") && session.shows(" 1/2 "),
        "{}",
        session.dump()
    );
}
