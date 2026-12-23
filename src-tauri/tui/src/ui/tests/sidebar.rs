use crate::ui::tests::apps::app;
use crate::ui::tests::drawing::{line_with, screen};

#[test]
fn the_sidebar_lists_branches_under_a_counted_heading_with_head_marked() {
    let mut app = app();

    let screen = screen(&mut app, 120, 10);

    assert!(line_with(&screen, "LOCAL (1)").contains('▾'));
    assert!(line_with(&screen, "• main").contains("HEAD"));
    assert!(screen[0].contains("main"), "{:?}", screen[0]);
}
