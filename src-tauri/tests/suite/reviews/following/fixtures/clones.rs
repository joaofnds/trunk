use trunk_git::commit_id::CommitId;
use trunk_git::test_repo::git;
use trunk_review::reviewdb::Store;

use crate::common::context::TestContext;
use crate::reviews::following::fixtures::comments::comment_on;

pub(crate) fn behind_upstream() -> TestContext {
    TestContext::builder()
        .with_a_commit_behind_upstream("a.txt")
        .build()
}

/// Comments on the local commit and pulls with rebase in a terminal, returning
/// the commit that left the graph. The comment gives the next publication's
/// follow a thread to move, so the follow a test waits out has real work.
pub(crate) fn commented_then_pulled_with_rebase(ctx: &TestContext, store: &Store) -> CommitId {
    let written_on = ctx.id_of("HEAD");
    comment_on(store, ctx, written_on);
    git(ctx.repo_path(), &["pull", "--rebase", "--quiet"]);

    written_on
}
