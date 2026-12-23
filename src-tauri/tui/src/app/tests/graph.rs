use crate::app::tests::apps::app;
use crate::app::{Action, Motion};

#[test]
fn moving_down_stops_at_the_last_row() {
    let mut app = app();

    for _ in 0..5 {
        app.apply(Action::Move(Motion::Down), 10);
    }

    assert_eq!(app.graph.row(), 2);
}

#[test]
fn a_page_up_moves_by_a_page_and_stops_at_the_top() {
    let mut app = app();
    app.apply(Action::Move(Motion::Bottom), 10);

    app.apply(Action::Move(Motion::PageUp), 1);
    let one_page_up = app.graph.row();
    app.apply(Action::Move(Motion::PageUp), 10);

    assert_eq!((one_page_up, app.graph.row()), (1, 0));
}

#[test]
fn half_a_page_moves_half_the_rows_a_page_holds_and_at_least_one() {
    let mut app = app();

    app.apply(Action::HalfPageDown, 4);
    let down = app.graph.row();
    app.apply(Action::HalfPageUp, 1);

    assert_eq!((down, app.graph.row()), (2, 1));
}

#[test]
fn moving_up_stops_at_the_first_row_and_top_returns_to_it() {
    let mut app = app();
    app.apply(Action::Move(Motion::Up), 10);
    let after_up = app.graph.row();
    app.apply(Action::Move(Motion::Bottom), 10);

    app.apply(Action::Move(Motion::Top), 10);

    assert_eq!((after_up, app.graph.row()), (0, 0));
}

#[test]
fn a_page_down_moves_by_a_page_and_stops_at_the_bottom() {
    let mut app = app();

    app.apply(Action::Move(Motion::PageDown), 1);
    let one_page_down = app.graph.row();
    app.apply(Action::Move(Motion::PageDown), 10);

    assert_eq!((one_page_down, app.graph.row()), (1, 2));
}
