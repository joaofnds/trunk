use crate::common::rendered_threads::rendered_threads;
use trunk_git::commit_id::CommitId;
use trunk_lib::commands::review::RenderedThread;
use trunk_review::anchor::{Anchor, FileLines, Side, Source};
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::Store;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission::submit;
use trunk_review::target::{Scope, Target};

use crate::common::context::TestContext;

pub(crate) fn comment_on(
    store: &Store,
    ctx: &TestContext,
    commit_oid: CommitId,
    line: u32,
) -> ThreadId {
    comment_with(
        store,
        ctx,
        commit_oid,
        Side::New,
        (line, line),
        Scope::Lines,
    )
}

pub(crate) fn comment_with(
    store: &Store,
    ctx: &TestContext,
    commit_oid: CommitId,
    side: Side,
    (start_line, end_line): (u32, u32),
    scope: Scope,
) -> ThreadId {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let request = NewThread {
        text: "why four?".to_string(),
        target: Target::Diff {
            anchor: Anchor {
                commit_oid,
                lines: FileLines {
                    file_path: "a.txt".to_string(),
                    source: Source::Diff,
                    side,
                    start_line,
                    end_line,
                },
            },
            scope,
        },
        cached_excerpt: Some("four".to_string()),
        delivery: Delivery::Send,
    };

    submit(store, &canonical, request, 1_000).unwrap()
}

pub(crate) fn thread(store: &Store, ctx: &TestContext, id: &ThreadId) -> RenderedThread {
    let canonical = ctx.repo_path().canonicalize().unwrap();

    rendered_threads(store, &canonical, None)
        .unwrap()
        .into_iter()
        .find(|thread| thread.id == *id)
        .unwrap()
}

pub(crate) fn review_of(store: &Store, ctx: &TestContext) -> ReviewId {
    let canonical = ctx.repo_path().canonicalize().unwrap();

    store
        .read(|conn| reviewdb::reviews::active(conn, &canonical))
        .unwrap()
        .unwrap()
}
