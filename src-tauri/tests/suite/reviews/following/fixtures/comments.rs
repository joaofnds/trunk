use trunk_git::commit_id::CommitId;
use trunk_lib::commands::review::RenderedThread;
use trunk_review::reviewdb::Store;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::submission::submit;
use trunk_review::test_review::Comment;

use crate::common::context::TestContext;
use crate::common::rendered_threads::rendered_threads;

/// On the line `local adds four` added.
pub(crate) fn comment_on(store: &Store, ctx: &TestContext, commit: CommitId) -> ThreadId {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let comment = Comment::saying("why four?").on_lines_in(commit, "a.txt", 4..=4);

    submit(store, &canonical, comment.into(), 1_000).unwrap()
}

pub(crate) fn thread(store: &Store, ctx: &TestContext, id: &ThreadId) -> RenderedThread {
    let canonical = ctx.repo_path().canonicalize().unwrap();

    rendered_threads(store, &canonical, None)
        .unwrap()
        .into_iter()
        .find(|thread| thread.id == *id)
        .unwrap()
}
