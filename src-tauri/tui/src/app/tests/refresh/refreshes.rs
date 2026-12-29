use trunk_git::commit_id::CommitId;

use crate::app::tests::apps::main_at_c;
use crate::app::{App, History};
use crate::detail::Selection;

pub(super) fn commit_c_selected() -> Selection {
    Selection::Commit(CommitId::repeating('c'))
}

pub(super) fn refresh_a_clean_worktree(app: &mut App) {
    app.reload(main_at_c());
}

pub(super) fn refresh_a_dirty_worktree(app: &mut App) {
    app.reload(History {
        worktree_dirty: true,
        ..main_at_c()
    });
}
