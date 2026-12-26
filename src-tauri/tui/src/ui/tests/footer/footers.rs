use crate::app::{Action, App};
use crate::detail::Changeset;
use crate::ui::tests::apps::{sample_diff, uncommitted, wip_app};
use crate::ui::tests::drawing::screen;

pub(super) fn footer(app: &mut App) -> String {
    screen(app, 132, 12)[11].clone()
}

pub(super) fn wip_diff_app(moves: &[Action], changeset: Changeset) -> App {
    let mut app = wip_app(uncommitted(Vec::new()));
    app.apply(Action::FocusRight, 1);
    for &action in moves {
        app.apply(action, 1);
    }
    app.apply(Action::Open, 1);
    app.show_diff(changeset, "a.rs".into(), Ok(sample_diff()));

    app
}
