use trunk_git::diff::Hunk;

use crate::app::tests::apps::{
    conflicted_files_app, files_app, two_hunks, two_hunks_app, unstaged_diff_app, wip_files_app,
};
use crate::app::{Action, App, Job, Motion};
use crate::detail::Changeset;
use crate::staging::{Part, Staging};

/// The app on the WIP row's files with the diff of `b`, staged, open on its two hunks.
fn staged_diff_app() -> App {
    let mut app = wip_files_app();
    app.apply(Action::Move(Motion::Down), 10);
    app.apply(Action::Open, 10);
    app.show_diff(Changeset::Staged, "b".into(), Ok(two_hunks()));
    app
}

fn shown_hunk(position: usize) -> Hunk {
    two_hunks().hunks.swap_remove(position)
}

macro_rules! staging_cases {
        ($($name:ident: $app:expr, [$($move:expr),*], $action:expr => $job:expr,)*) => {$(
            #[test]
            fn $name() {
                let mut app = $app;
                $(app.apply($move, 10);)*

                let job = app.apply($action, 10);

                assert_eq!(job, $job);
            }
        )*};
    }

staging_cases! {
    s_on_an_unstaged_file_asks_to_stage_it:
        wip_files_app(), [], Action::Stage => Some(Job::Staging(Staging::Stage(Part::File("a".into())))),
    s_on_a_staged_file_asks_for_nothing: wip_files_app(), [Action::Move(Motion::Down)], Action::Stage => None,
    u_on_a_staged_file_asks_to_unstage_it: wip_files_app(), [Action::Move(Motion::Down)], Action::Unstage
        => Some(Job::Staging(Staging::Unstage(Part::File("b".into())))),
    u_on_an_unstaged_file_asks_for_nothing: wip_files_app(), [], Action::Unstage => None,
    s_on_a_conflicted_file_asks_for_nothing: conflicted_files_app(), [], Action::Stage => None,
    u_on_a_conflicted_file_asks_for_nothing:
        conflicted_files_app(), [], Action::Unstage => None,
    s_on_a_commits_file_asks_for_nothing: files_app(), [], Action::Stage => None,
    u_on_a_commits_file_asks_for_nothing: files_app(), [], Action::Unstage => None,
    s_on_the_graph_asks_for_nothing: wip_files_app(), [Action::Back], Action::Stage => None,
    s_in_an_unstaged_diff_asks_to_stage_the_hunk_under_the_cursor: unstaged_diff_app(), [], Action::Stage
        => Some(Job::Staging(Staging::Stage(Part::Hunk("a".into(), shown_hunk(0))))),
    s_on_a_line_inside_a_hunk_asks_to_stage_that_hunk:
        unstaged_diff_app(), [Action::Move(Motion::Down), Action::Move(Motion::Down)], Action::Stage
        => Some(Job::Staging(Staging::Stage(Part::Hunk("a".into(), shown_hunk(0))))),
    s_on_the_last_line_of_a_hunk_asks_to_stage_that_hunk:
        unstaged_diff_app(), [Action::Move(Motion::Down), Action::Move(Motion::Down), Action::Move(Motion::Down)], Action::Stage
        => Some(Job::Staging(Staging::Stage(Part::Hunk("a".into(), shown_hunk(0))))),
    s_after_the_next_hunk_asks_to_stage_that_hunk:
        unstaged_diff_app(), [Action::NextHunk], Action::Stage
        => Some(Job::Staging(Staging::Stage(Part::Hunk("a".into(), shown_hunk(1))))),
    u_in_a_staged_diff_asks_to_unstage_the_hunk_under_the_cursor: staged_diff_app(), [], Action::Unstage
        => Some(Job::Staging(Staging::Unstage(Part::Hunk("b".into(), shown_hunk(0))))),
    u_in_an_unstaged_diff_asks_for_nothing: unstaged_diff_app(), [], Action::Unstage => None,
    s_in_a_staged_diff_asks_for_nothing: staged_diff_app(), [], Action::Stage => None,
    s_in_a_commits_diff_asks_for_nothing: two_hunks_app(), [], Action::Stage => None,
    s_in_a_diff_still_showing_the_file_before_asks_for_nothing:
        unstaged_diff_app(), [Action::NextFile], Action::Stage => None,
}
