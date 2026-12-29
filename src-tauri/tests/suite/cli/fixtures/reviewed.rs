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

pub(crate) struct Reviewed {
    pub(crate) context: TestContext,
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

    pub(crate) fn over(context: TestContext) -> Self {
        let store = reviewdb::open(context.data_dir()).unwrap();
        let canonical = context.repo_path().canonicalize().unwrap();
        let titled = |title, now| {
            store
                .write(|transaction| {
                    let review = reviews::create(transaction, &canonical, now)?;
                    reviews::rename(transaction, &canonical, &review, title, now)?;

                    Ok(review)
                })
                .unwrap()
        };
        let unsent = titled("draft in progress", 100);
        let sent = titled("ready for reading", 200);
        let note = Comment::saying("a note").into();
        let note = store
            .write(|transaction| stored_threads::insert(transaction, &sent, note, 300))
            .unwrap();

        Self {
            context,
            store,
            canonical,
            sent,
            unsent,
            note,
        }
    }

    pub(crate) fn watch(&self) -> WatchChild {
        WatchChild::spawn(&self.context)
    }

    pub(crate) fn watch_json(&self) -> WatchChild {
        WatchChild::spawn_json(&self.context)
    }
}
