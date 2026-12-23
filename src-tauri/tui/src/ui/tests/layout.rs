use ratatui::layout::Rect;
use trunk_git::error::{Code, TrunkError};

use crate::app::Action;
use crate::ui::page;
use crate::ui::tests::apps::{app, detail_app};
use crate::ui::tests::drawing::{cells, line_with, screen};

#[test]
fn a_page_is_the_rows_the_focused_pane_shows() {
    let area = Rect::new(0, 0, 80, 10);
    let mut app = app();
    app.apply(Action::ToggleDetail, 7);
    let graph = page(area, &app);
    app.apply(Action::PreviousPane, 7);
    let sidebar = page(area, &app);
    app.apply(Action::ToggleDetail, 7);
    app.apply(Action::PreviousPane, 7);

    assert_eq!((graph, sidebar, page(area, &app)), (7, 8, 7));
}

#[test]
fn a_hidden_sidebar_gives_the_graph_the_whole_width() {
    let mut app = app();
    app.apply(Action::ToggleSidebar, 7);

    let screen = screen(&mut app, 120, 10);

    assert!(screen[1].starts_with(" BRANCH/TAG"), "{:?}", screen[1]);
    assert!(!screen.iter().any(|line| line.contains("LOCAL")));
}

#[test]
fn a_hidden_detail_pane_leaves_the_graph_its_width() {
    let mut app = app();

    let screen = screen(&mut app, 132, 10);

    assert!(screen[1].trim_end().ends_with("SHA"), "{:?}", screen[1]);
}

#[test]
fn the_graph_stops_a_cell_short_of_the_detail_pane() {
    let mut app = detail_app(Err(TrunkError::new(Code::NotFound, "unread")));

    let screen = cells(&mut app, 160, 10);

    let (sha_end, margin, divider) = (&screen[2][118], &screen[2][119], &screen[2][120]);
    assert_eq!(
        (sha_end.as_str(), margin.as_str(), divider.as_str()),
        ("4", " ", "│")
    );
}

#[test]
fn the_key_list_shows_over_the_panes() {
    let mut app = app();
    app.apply(Action::Help, 1);

    let screen = screen(&mut app, 132, 30);

    assert!(line_with(&screen, "J/K").contains("next or previous file"));
}
