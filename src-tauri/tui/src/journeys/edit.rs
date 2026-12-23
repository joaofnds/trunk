//! Journeys where the reader opens a file in their editor and comes back to the app.

use tempfile::TempDir;
use trunk_git::test_repo::fixture;

use super::session::Session;
use super::two_files::{session, two_files_changed};
use crate::app::EditorFailure;
use crate::fake_editor::{Opened, exited_with};
use crate::fixture::commit_files;

#[test]
fn e_on_a_file_opens_it_in_the_editor() {
    let mut session = session();
    session.press("<enter>j");

    session.press("e");

    assert_eq!(
        session.opened(),
        [Opened {
            file: session.path_of("b.txt"),
            line: None,
            keys_waiting: 0,
        }]
    );
}

#[test]
fn e_in_the_diff_opens_the_file_at_the_line_under_the_cursor() {
    let mut session = Session::open(two_files_changed(), 150, 12);
    session.press("<enter><enter>}");

    session.press("e");

    assert_eq!(
        session.opened(),
        [Opened {
            file: session.path_of("a.txt"),
            line: Some(17),
            keys_waiting: 0,
        }]
    );
}

/// A bare clone of a repository whose one commit adds a file named `config`, the name
/// of a file every git directory holds.
fn bare_clone_committing_a_file_named_config() -> TempDir {
    let (origin, repo) = fixture();
    commit_files(&repo, &[("config", Some("committed\n"))], "add config");
    let bare = TempDir::new().unwrap();
    git2::build::RepoBuilder::new()
        .bare(true)
        .clone(origin.path().to_str().unwrap(), bare.path())
        .unwrap();

    bare
}

#[test]
fn e_in_a_repository_without_a_working_tree_says_so_and_opens_nothing() {
    let mut session = Session::open(bare_clone_committing_a_file_named_config(), 150, 30);
    session.press("<enter>");

    session.press("e");

    assert!(
        session.opened().is_empty()
            && session
                .footer()
                .starts_with(" config is not a file in the working tree"),
        "{:?}\n{}",
        session.opened(),
        session.dump()
    );
}

#[test]
fn e_on_a_file_gone_from_the_working_tree_says_so_and_opens_nothing() {
    let mut session = session();
    session.delete("a.txt");
    session.press("<enter>");

    session.press("e");

    assert!(
        session.opened().is_empty()
            && session
                .footer()
                .starts_with(" a.txt is not a file in the working tree"),
        "{:?}\n{}",
        session.opened(),
        session.dump()
    );
}

#[test]
fn an_editor_that_fails_says_how_in_the_footer() {
    let mut session = session();
    session.editor_fails(EditorFailure::Exit(exited_with(1)));
    session.press("<enter>");

    session.press("e");

    assert!(
        session
            .footer()
            .starts_with(" the editor ended with exit status: 1"),
        "{}",
        session.dump()
    );
}

#[test]
fn the_app_is_drawn_whole_again_over_what_the_editor_left() {
    let mut session = session();
    session.press("<enter>");

    session.press("e");

    assert!(
        session.shows("second: edit both files"),
        "{}",
        session.dump()
    );
}

#[test]
fn keys_typed_ahead_of_the_editor_wait_for_it_and_then_reach_the_app() {
    let mut session = session();
    session.press("<enter>");

    session.type_ahead("eje");

    assert_eq!(
        session.opened(),
        [
            Opened {
                file: session.path_of("a.txt"),
                line: None,
                keys_waiting: 2,
            },
            Opened {
                file: session.path_of("b.txt"),
                line: None,
                keys_waiting: 0,
            },
        ]
    );
}

#[test]
fn the_next_key_takes_the_editors_notice_away() {
    let mut session = session();
    session.editor_fails(EditorFailure::Exit(exited_with(1)));
    session.press("<enter>e");

    session.press("j");

    assert!(
        session.footer().starts_with(" ? keys   j/k file"),
        "{}",
        session.dump()
    );
}
