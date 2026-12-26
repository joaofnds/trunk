use std::path::PathBuf;

use trunk_git::commit_id::CommitId;

use super::Comment;
use crate::contents::{StoredContents, StoredReviews, StoredThread};
use crate::reviewdb::ids::{ReviewId, ThreadId};
use crate::reviewdb::reviews::Review;
use crate::reviewdb::threads::Thread;
use crate::reviewdb::{self, Store};
use crate::submission::submit;
use crate::test_context::TestContext;

/// A repository and the reviews left on it, in a store of their own.
pub(crate) struct ReviewRepo {
    pub(crate) ctx: TestContext,
    pub(crate) store: Store,
    pub(crate) canonical: PathBuf,
}

impl ReviewRepo {
    pub(crate) fn empty() -> Self {
        Self::over(TestContext::new_empty())
    }

    /// `a.txt` in the one commit.
    pub(crate) fn new() -> Self {
        Self::holding("one")
    }

    pub(crate) fn holding(content: &str) -> Self {
        Self::over(
            TestContext::builder()
                .with_file("a.txt", content)
                .with_commit("c1")
                .build(),
        )
    }

    pub(crate) fn over(ctx: TestContext) -> Self {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        let canonical = ctx.repo_path().canonicalize().unwrap();

        Self {
            ctx,
            store,
            canonical,
        }
    }

    /// The same repository and store, as a restart finds them.
    pub(crate) fn reopened(self) -> Self {
        let Self { ctx, store, .. } = self;
        drop(store);

        Self::over(ctx)
    }

    pub(crate) fn submit(&self, comment: Comment, now: i64) -> ThreadId {
        submit(&self.store, &self.canonical, comment.into(), now).unwrap()
    }

    pub(crate) fn comment(&self, text: &str) -> ThreadId {
        self.submit(Comment::saying(text).on_some_code(), 1_000)
    }

    pub(crate) fn comment_on(&self, commit: CommitId, now: i64) -> ThreadId {
        let comment = Comment::saying("about the commit").on_lines_in(commit, "a.txt", 1..=1);

        self.submit(comment, now)
    }

    pub(crate) fn only_review(&self) -> Review {
        self.store
            .read(|conn| reviewdb::reviews::list(conn, &self.canonical))
            .unwrap()
            .pop()
            .expect("the repository has a review")
    }

    pub(crate) fn archive(&self, now: i64) -> ReviewId {
        let review = self.only_review().id;
        self.store
            .write(|tx| reviewdb::reviews::archive(tx, &self.canonical, &review, now))
            .unwrap();

        review
    }

    pub(crate) fn threads(&self) -> Vec<StoredThread> {
        StoredReviews::read(&self.store, &self.canonical)
            .unwrap()
            .active
            .map(|contents| contents.threads)
            .unwrap_or_default()
    }

    pub(crate) fn threads_of(&self, review: &ReviewId) -> Vec<StoredThread> {
        StoredContents::of_review(&self.store, &self.canonical, review.clone())
            .unwrap()
            .threads
    }

    pub(crate) fn thread(&self, id: &ThreadId) -> StoredThread {
        self.threads()
            .into_iter()
            .find(|stored| stored.thread.id == *id)
            .expect("the active review holds the thread")
    }

    pub(crate) fn only_thread(&self) -> Thread {
        self.threads().remove(0).thread
    }

    pub(crate) fn delete_thread(&self, id: &ThreadId) {
        self.store
            .write(|tx| reviewdb::threads::delete(tx, &self.canonical, id))
            .unwrap();
    }

    pub(crate) fn edit(&self, content: &str) {
        std::fs::write(self.ctx.repo_path().join("a.txt"), content).unwrap();
    }
}
