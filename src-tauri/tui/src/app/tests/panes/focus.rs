use crate::app::{Action, App, Focus};

pub(super) fn focus_after(app: &mut App, action: Action, times: usize) -> Vec<Focus> {
    (0..times)
        .map(|_| {
            app.apply(action, 10);
            app.focus()
        })
        .collect()
}
