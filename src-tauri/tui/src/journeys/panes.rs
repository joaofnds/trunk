//! Journeys between the panes and through what they hold.

use super::session::Session;
use super::two_files::{session, two_files_changed};

#[test]
fn enter_on_a_commit_and_then_on_its_first_file_opens_that_files_diff() {
    let mut session = session();

    session.press("<enter><enter>");

    assert!(
        session.shows(" DIFF") && session.shows("LINE TWO") && session.shows(" 1/2 "),
        "{}",
        session.dump()
    );
}

#[test]
fn a_capital_j_in_the_diff_opens_the_next_files_diff() {
    let mut session = session();

    session.press("<enter><enter>J");

    assert!(
        session.shows("gamma") && session.shows(" 2/2 "),
        "{}",
        session.dump()
    );
}

#[test]
fn esc_backs_out_of_the_diff_to_the_files_and_then_to_the_graph() {
    let mut session = session();
    session.press("<enter><enter>");

    session.press("<esc>");
    let in_files = session.footer();
    session.press("<esc>");

    assert!(
        in_files.starts_with(" ? keys   j/k file   enter diff")
            && session
                .footer()
                .starts_with(" ? keys   j/k move   enter files")
            && !session.shows(" DIFF"),
        "{in_files}\n{}",
        session.dump()
    );
}

#[test]
fn q_backs_out_of_the_diff_and_the_files_and_then_quits() {
    let mut session = session();
    session.press("<enter><enter>");

    session.press("qq");
    let quit_early = session.app.quit;
    session.press("q");

    assert_eq!((quit_early, session.app.quit), (false, true));
}

#[test]
fn the_next_hunk_brings_the_second_change_to_the_top_of_the_diff() {
    let mut session = Session::open(two_files_changed(), 150, 12);
    session.press("<enter><enter>");

    session.press("}");

    assert!(
        session.rows()[2].contains("@@ -17,7 +17,7 @@"),
        "{}",
        session.dump()
    );
}

#[test]
fn ctrl_d_in_the_diff_moves_its_cursor_half_a_page() {
    let mut session = Session::open(two_files_changed(), 150, 12);
    session.press("<enter><enter>");

    session.press("<c-d>e");

    assert_eq!(session.opened()[0].line, Some(3));
}

#[test]
fn h_reaches_the_sidebar_and_esc_returns_to_the_graph() {
    let mut session = session();

    session.press("h");
    let in_sidebar = session.footer();
    session.press("<esc>");

    assert!(
        in_sidebar.starts_with(" ? keys   j/k move   enter show")
            && session
                .footer()
                .starts_with(" ? keys   j/k move   enter files"),
        "{in_sidebar}\n{}",
        session.dump()
    );
}

#[test]
fn l_from_the_graph_reaches_the_files_and_enter_opens_the_selected_one() {
    let mut session = session();

    session.press("lj<enter>");

    assert!(
        session.shows("gamma") && session.shows(" 2/2 "),
        "{}",
        session.dump()
    );
}

#[test]
fn the_key_list_opens_with_a_question_mark_and_the_next_key_only_closes_it() {
    let mut session = session();

    session.press("?");
    let opened = session.shows("Keys");
    session.press("j");

    assert_eq!(
        (opened, session.shows("Keys"), session.app.graph.row()),
        (true, false, 0)
    );
}

#[test]
fn a_key_that_does_nothing_else_still_closes_the_key_list() {
    let mut session = session();
    session.press("?");

    session.press("x");

    assert!(!session.shows("Keys"), "{}", session.dump());
}

#[test]
fn hiding_the_sidebar_from_the_diff_leaves_the_focus_on_the_diff() {
    let mut session = session();
    session.press("<enter><enter>h");

    session.press("[");

    assert!(
        session.footer().starts_with(" ? keys   j/k move"),
        "{}",
        session.dump()
    );
}

#[test]
fn hiding_the_detail_from_the_files_beside_a_diff_returns_to_the_diff() {
    let mut session = session();
    session.press("<enter><enter>l");

    session.press("]");

    assert!(
        session.footer().starts_with(" ? keys   j/k move"),
        "{}",
        session.dump()
    );
}
