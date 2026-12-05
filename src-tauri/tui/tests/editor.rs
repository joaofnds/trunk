//! The terminal handed to the reader's editor and taken back, with the app run as a
//! reader runs it.

mod support;

use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

use rustix::process::Signal;
use support::{
    ENTERS_ITS_SCREEN, Editor, LEAVES_ITS_SCREEN, SHOWS_THE_CURSOR, TerminalApp, Waited, includes,
};

#[test]
fn the_editor_gets_the_terminal_as_the_app_found_it() {
    let mut app = TerminalApp::setup(Editor::Tidy);

    app.open_the_file_in_the_editor();

    assert_eq!(app.terminal_settings(), app.settings_before_it_started());
}

#[test]
fn the_editor_draws_on_the_main_screen_with_the_cursor_shown() {
    let mut app = TerminalApp::setup(Editor::Tidy);

    let handing_over = app.open_the_file_in_the_editor();

    assert_eq!(
        (
            includes(&handing_over, LEAVES_ITS_SCREEN),
            includes(&handing_over, SHOWS_THE_CURSOR)
        ),
        (true, true)
    );
}

#[test]
fn the_app_takes_the_terminal_back_as_it_had_it_when_the_editor_closes() {
    let mut app = TerminalApp::setup(Editor::Tidy);
    let the_apps_own = app.terminal_settings();
    app.open_the_file_in_the_editor();

    app.close_the_editor();

    assert_eq!(app.terminal_settings(), the_apps_own);
}

#[test]
fn the_app_draws_its_panes_on_its_own_screen_again_when_the_editor_closes() {
    let mut app = TerminalApp::setup(Editor::Tidy);
    app.open_the_file_in_the_editor();

    let taking_back = app.close_the_editor();

    assert!(includes(&taking_back, ENTERS_ITS_SCREEN));
}

#[test]
fn a_key_typed_as_the_editor_closes_is_the_next_key_the_app_reads() {
    let mut app = TerminalApp::setup(Editor::Tidy);
    app.open_the_file_in_the_editor();

    app.type_into_the_editor("done\nQ");

    assert_eq!(
        app.wait_for_the_panes(),
        Waited::Ended(ExitStatus::default())
    );
}

macro_rules! interrupted_editor_cases {
    ($($name:ident: $keys:expr,)*) => {$(
        #[test]
        fn $name() {
            let mut app = TerminalApp::setup(Editor::Tidy);
            app.open_the_file_in_the_editor();

            app.type_into_the_editor($keys);
            app.wait_for_the_terminal_back();
            app.quit();

            assert_eq!(app.ended_with(), ExitStatus::default());
        }
    )*};
}

interrupted_editor_cases! {
    ctrl_c_in_the_editor_ends_the_editor_and_not_the_app: "\x03",
    ctrl_backslash_in_the_editor_ends_the_editor_and_not_the_app: "\x1c",
}

#[test]
fn an_interrupt_after_the_editor_closes_ends_the_app() {
    let mut app = TerminalApp::setup(Editor::Tidy);
    app.open_the_file_in_the_editor();
    app.close_the_editor();

    app.interrupt();

    assert_eq!(app.ended_with().signal(), Some(Signal::INT.as_raw()));
}

#[test]
fn an_editor_that_leaves_echo_off_leaves_the_terminal_as_found_once_the_app_quits() {
    let mut app = TerminalApp::setup(Editor::LeavingEchoOff);
    app.open_the_file_in_the_editor();
    app.close_the_editor();

    app.quit();

    assert_eq!(app.terminal_settings(), app.settings_before_it_started());
}
