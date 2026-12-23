use crate::app::tests::apps::{app, files_app};
use crate::app::{Action, Focus};

#[test]
fn going_back_closes_the_diff_and_returns_to_the_detail_pane() {
    let mut app = files_app();
    app.apply(Action::Open, 10);

    app.apply(Action::Back, 10);

    assert!(!app.diff_shown());
    assert_eq!(app.focus(), Focus::Detail);
    assert_eq!(app.diff_wanted(), None);
}

#[test]
fn going_back_from_the_diff_with_the_files_hidden_returns_to_the_graph() {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.apply(Action::ToggleDetail, 10);

    app.apply(Action::Back, 10);

    assert_eq!((app.focus(), app.diff_shown()), (Focus::Graph, false));
}

#[test]
fn opening_a_commit_focuses_its_files_showing_the_detail_pane_if_hidden() {
    let mut app = app();
    app.apply(Action::ToggleDetail, 10);

    app.apply(Action::Open, 10);

    assert_eq!((app.focus(), app.detail_shown()), (Focus::Detail, true));
}

#[test]
fn going_back_from_the_files_returns_to_the_graph() {
    let mut app = files_app();

    app.apply(Action::Back, 10);

    assert_eq!(app.focus(), Focus::Graph);
}

#[test]
fn going_back_from_the_sidebar_returns_to_the_diff_it_left() {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.apply(Action::PreviousPane, 10);

    app.apply(Action::Back, 10);

    assert_eq!((app.focus(), app.diff_shown()), (Focus::Diff, true));
}

#[test]
fn going_back_from_the_files_with_the_diff_open_closes_the_diff_first() {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.apply(Action::NextPane, 10);

    app.apply(Action::Back, 10);

    assert_eq!((app.focus(), app.diff_shown()), (Focus::Detail, false));
}

#[test]
fn going_back_on_the_graph_leaves_the_app_running() {
    let mut app = app();

    app.apply(Action::Back, 10);

    assert_eq!((app.focus(), app.quit), (Focus::Graph, false));
}

#[test]
fn closing_backs_out_of_the_diff_and_the_files_before_it_quits() {
    let mut app = files_app();
    app.apply(Action::Open, 10);

    let mut steps = Vec::new();
    for _ in 0..3 {
        app.apply(Action::Close, 10);
        steps.push((app.focus(), app.quit));
    }

    assert_eq!(
        steps,
        [
            (Focus::Detail, false),
            (Focus::Graph, false),
            (Focus::Graph, true)
        ]
    );
}
