use crate::app::tests::apps::app;
use crate::app::{Action, Motion};

#[test]
fn the_key_list_closes_on_the_next_key_which_does_nothing_else() {
    let mut app = app();

    app.apply(Action::Help, 10);
    let opened = app.help_shown();
    app.apply(Action::Move(Motion::Down), 10);

    assert_eq!(
        (opened, app.help_shown(), app.graph.row()),
        (true, false, 0)
    );
}

#[test]
fn quitting_from_the_key_list_quits() {
    let mut app = app();
    app.apply(Action::Help, 10);

    app.apply(Action::Quit, 10);

    assert!(app.quit);
}
