use trunk_git::refs::{Refs, RemoteTrackingBranch};

use crate::app::{App, History};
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

#[test]
fn a_branch_of_no_remote_is_listed_under_unknown() {
    let refs = Refs {
        remote: vec![RemoteTrackingBranch {
            short_name: "standalone".to_owned(),
            remote: None,
            tip: None,
        }],
        ..Refs::default()
    };
    let history = History {
        refs,
        ..History::default()
    };
    let mut app = App::new("repo".to_owned(), history);

    let screen = screen(&mut app, 120, 10);

    line_with(&screen, "◦ unknown");
    line_with(&screen, "standalone");
}
