use crate::app::tests::apps::{app, files_app, two_hunks_app};
use crate::app::{Action, Edit, EditorFailure, Focus, Job, Motion, Notice};
use crate::fake_editor::exited_with;

#[test]
fn edit_in_the_files_asks_for_the_selected_file_with_no_line() {
    let mut app = files_app();
    app.apply(Action::Move(Motion::Down), 10);

    let job = app.apply(Action::Edit, 10);

    assert_eq!(
        job,
        Some(Job::Edit(Edit {
            path: "two".into(),
            line: None
        }))
    );
}

#[test]
fn edit_on_the_graph_asks_for_no_file() {
    let mut app = files_app();
    app.apply(Action::Back, 10);

    let job = app.apply(Action::Edit, 10);

    assert_eq!((app.focus(), job), (Focus::Graph, None));
}

macro_rules! edit_notice_cases {
        ($($name:ident: $notice:expr,)*) => {$(
            #[test]
            fn $name() {
                let read_failed = Notice::ReadFailed("locked".to_owned());
                let mut app = app();
                app.note(read_failed.clone());
                app.note($notice);

                app.apply(Action::Move(Motion::Down), 10);

                assert_eq!(app.notice(), Some(&read_failed));
            }
        )*};
    }

edit_notice_cases! {
    the_next_action_takes_away_the_notice_that_a_path_is_not_a_file:
        Notice::NotAFile("gone.txt".into()),
    the_next_action_takes_away_the_notice_that_the_editor_failed:
        Notice::EditorFailed(EditorFailure::Exit(exited_with(1))),
}

#[test]
fn edit_in_the_diff_asks_for_its_file_at_the_line_under_the_cursor() {
    let mut app = two_hunks_app();
    app.apply(Action::NextHunk, 10);

    let job = app.apply(Action::Edit, 10);

    assert_eq!(
        job,
        Some(Job::Edit(Edit {
            path: "one".into(),
            line: Some(9)
        }))
    );
}

#[test]
fn edit_after_closing_the_diff_asks_for_its_file_with_no_line() {
    let mut app = two_hunks_app();
    app.apply(Action::NextHunk, 10);
    app.apply(Action::Back, 10);

    let job = app.apply(Action::Edit, 10);

    assert_eq!(
        job,
        Some(Job::Edit(Edit {
            path: "one".into(),
            line: None
        }))
    );
}

#[test]
fn edit_before_the_next_files_diff_is_read_asks_for_that_file_with_no_line() {
    let mut app = two_hunks_app();
    app.apply(Action::NextHunk, 10);
    app.apply(Action::NextFile, 10);

    let job = app.apply(Action::Edit, 10);

    assert_eq!(
        job,
        Some(Job::Edit(Edit {
            path: "two".into(),
            line: None
        }))
    );
}
