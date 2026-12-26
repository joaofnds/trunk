mod answers;
mod changes;
mod kept;
mod rewrites;
mod threads;
mod uncommitted;

use std::path::PathBuf;

use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::{self, Store, reviews, threads as stored_threads};
use trunk_review::test_review::Comment;

use crate::cli::fixtures::watch_child::WatchChild;
use crate::common::context::TestContext;

/// A repository with a review the agent was sent, which holds one note, and one it was not.
pub(crate) struct Reviewed {
    pub(crate) ctx: TestContext,
    pub(crate) store: Store,
    pub(crate) canonical: PathBuf,
    pub(crate) sent: ReviewId,
    pub(crate) unsent: ReviewId,
    pub(crate) note: ThreadId,
}

impl Reviewed {
    pub(crate) fn new() -> Self {
        Self::over(
            TestContext::builder()
                .with_file("a.txt", "one\ntwo\nthree")
                .with_commit("c1")
                .build(),
        )
    }

    pub(crate) fn over(ctx: TestContext) -> Self {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        let canonical = ctx.repo_path().canonicalize().unwrap();
        let titled = |title, now| {
            store
                .write(|tx| {
                    let review = reviews::create(tx, &canonical, now)?;
                    reviews::rename(tx, &canonical, &review, title, now)?;

                    Ok(review)
                })
                .unwrap()
        };
        let unsent = titled("draft in progress", 100);
        let sent = titled("ready for reading", 200);
        let note = Comment::saying("a note").into();
        let note = store
            .write(|tx| stored_threads::insert(tx, &sent, note, 300))
            .unwrap();

        Self {
            ctx,
            store,
            canonical,
            sent,
            unsent,
            note,
        }
    }

    pub(crate) fn watch(&self) -> WatchChild {
        WatchChild::spawn(&self.ctx)
    }

    pub(crate) fn watch_json(&self) -> WatchChild {
        WatchChild::spawn_json(&self.ctx)
    }
}
