use trunk_git::diff::Hunk;

use crate::app::tests::apps::{two_hunks, wip_files_app};
use crate::app::{Action, App, Motion};
use crate::detail::{Changeset, Group};

pub(super) fn staged_diff_app() -> App {
    let mut app = wip_files_app();
    app.apply(Action::Move(Motion::Down), 10);
    app.apply(Action::Open, 10);
    app.show_diff(
        Changeset::Uncommitted(Group::Staged),
        "b".into(),
        Ok(two_hunks()),
    );

    app
}

pub(super) fn shown_hunk(position: usize) -> Hunk {
    two_hunks().hunks.swap_remove(position)
}
