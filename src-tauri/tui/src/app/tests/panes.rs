use crate::app::tests::apps::{app, files_app};
use crate::app::{Action, App, Focus};

fn focus_after(app: &mut App, action: Action, times: usize) -> Vec<Focus> {
    (0..times)
        .map(|_| {
            app.apply(action, 10);
            app.focus()
        })
        .collect()
}

#[test]
fn hiding_the_sidebar_moves_the_focus_to_the_graph_and_takes_it_out_of_the_cycle() {
    let mut app = app();
    app.apply(Action::PreviousPane, 10);

    app.apply(Action::ToggleSidebar, 10);
    let after_hiding = app.focus();
    app.apply(Action::PreviousPane, 10);

    assert!(!app.sidebar_shown());
    assert_eq!((after_hiding, app.focus()), (Focus::Graph, Focus::Detail));
}

#[test]
fn the_sidebar_shows_again_on_a_second_toggle() {
    let mut app = app();

    app.apply(Action::ToggleSidebar, 10);
    app.apply(Action::ToggleSidebar, 10);

    assert!(app.sidebar_shown());
}

#[test]
fn tab_visits_the_panes_left_to_right_and_wraps() {
    let mut app = app();

    let visited = focus_after(&mut app, Action::NextPane, 3);

    assert_eq!(visited, [Focus::Detail, Focus::Sidebar, Focus::Graph]);
}

#[test]
fn focusing_right_stops_at_the_rightmost_pane() {
    let mut app = app();

    assert_eq!(
        focus_after(&mut app, Action::FocusRight, 2),
        [Focus::Detail, Focus::Detail]
    );
}

#[test]
fn focusing_left_stops_at_the_leftmost_pane() {
    let mut app = app();

    assert_eq!(
        focus_after(&mut app, Action::FocusLeft, 2),
        [Focus::Sidebar, Focus::Sidebar]
    );
}

#[test]
fn back_tab_visits_the_panes_right_to_left_and_wraps() {
    let mut app = app();

    let visited = focus_after(&mut app, Action::PreviousPane, 3);

    assert_eq!(visited, [Focus::Sidebar, Focus::Detail, Focus::Graph]);
}

#[test]
fn hiding_the_detail_pane_moves_the_focus_to_the_graph_and_takes_it_out_of_the_cycle() {
    let mut app = app();
    app.apply(Action::NextPane, 10);

    app.apply(Action::ToggleDetail, 10);
    let after_hiding = app.focus();
    let visited = focus_after(&mut app, Action::NextPane, 2);

    assert!(!app.detail_shown());
    assert_eq!(after_hiding, Focus::Graph);
    assert_eq!(visited, [Focus::Sidebar, Focus::Graph]);
}

#[test]
fn the_detail_pane_shows_again_on_a_second_toggle() {
    let mut app = app();

    app.apply(Action::ToggleDetail, 10);
    app.apply(Action::ToggleDetail, 10);

    assert!(app.detail_shown());
}

#[test]
fn with_both_side_panes_hidden_tab_stays_on_the_graph() {
    let mut app = app();
    app.apply(Action::ToggleSidebar, 10);
    app.apply(Action::ToggleDetail, 10);

    let visited = focus_after(&mut app, Action::NextPane, 1);

    assert_eq!(visited, [Focus::Graph]);
}

#[test]
fn with_the_diff_open_tab_visits_it_in_the_graphs_place() {
    let mut app = files_app();
    app.apply(Action::Open, 10);

    let visited = focus_after(&mut app, Action::NextPane, 3);

    assert_eq!(visited, [Focus::Detail, Focus::Sidebar, Focus::Diff]);
}

#[test]
fn hiding_the_sidebar_leaves_the_focus_on_another_pane_where_it_was() {
    let mut app = files_app();
    app.apply(Action::FocusRight, 10);

    app.apply(Action::ToggleSidebar, 10);

    assert_eq!(app.focus(), Focus::Detail);
}
