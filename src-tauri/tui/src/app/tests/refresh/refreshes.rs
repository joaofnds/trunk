use trunk_git::commit_id::CommitId;

use crate::app::App;
use crate::app::tests::apps::main_at_c;
use crate::detail::Selection;

pub(super) fn commit_c_selected() -> Selection {
    Selection::Commit(CommitId::repeating('c'))
}

pub(super) fn refresh_a_clean_worktree(app: &mut App) {
    let (refs, commits) = main_at_c();

    app.reload(&refs, commits, false);
}

pub(super) fn refresh_a_dirty_worktree(app: &mut App) {
    let (refs, commits) = main_at_c();

    app.reload(&refs, commits, true);
}
