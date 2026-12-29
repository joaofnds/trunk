use std::path::PathBuf;

use trunk_git::commit_id::CommitId;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::reviews::Review;
use trunk_review::reviewdb::{self, Store};
use trunk_review::snapshot::SnapshotKind;
use trunk_review::snapshot_pins;
use trunk_review::submission::submit;
use trunk_review::test_review::Comment;

use crate::common::context::TestContext;

pub(crate) struct Stored {
    pub(crate) context: TestContext,
    pub(crate) store: Store,
    pub(crate) canonical: PathBuf,
}

impl Stored {
    pub(crate) fn new() -> Self {
        Self::over(
            TestContext::builder()
                .with_file("a.txt", "one")
                .with_commit("the commit under review")
                .build(),
        )
    }

    pub(crate) fn over(context: TestContext) -> Self {
        let store = reviewdb::open(context.data_dir()).unwrap();
        let canonical = context.repo_path().canonicalize().unwrap();

        Self {
            context,
            store,
            canonical,
        }
    }

    pub(crate) fn comment(&self, commit: CommitId) -> ThreadId {
        let comment = Comment::saying("about the commit").on_lines_in(commit, "a.txt", 1..=1);

        submit(&self.store, &self.canonical, comment.into(), 1_000).unwrap()
    }

    pub(crate) fn reviews(&self) -> Vec<Review> {
        self.store
            .read(|connection| reviewdb::reviews::list(connection, &self.canonical))
            .unwrap()
    }

    pub(crate) fn review_left_for_another(&self) -> (ReviewId, ReviewId) {
        self.comment(self.context.id_of("HEAD"));
        let left = self.reviews().remove(0).id;
        let active = self
            .store
            .write(|transaction| reviewdb::reviews::create_active(transaction, &self.canonical, 0))
            .unwrap();

        (left, active)
    }

    pub(crate) fn review_of_another_repository(&self) -> ReviewId {
        let elsewhere = self.canonical.join("elsewhere");

        self.store
            .write(|transaction| reviewdb::reviews::create(transaction, &elsewhere, 1_000))
            .unwrap()
    }

    pub(crate) fn snapshot(&self, content: &str) -> CommitId {
        self.context.write("a.txt", content);

        snapshot_pins::ensure(&self.store, &self.canonical, SnapshotKind::Workdir, 1_000).unwrap()
    }

    pub(crate) fn snapshot_no_thread_is_left_on(&self) -> CommitId {
        let stranded = self.snapshot("edit 1");
        let thread = self.comment(stranded);
        self.store
            .write(|transaction| reviewdb::threads::delete(transaction, &self.canonical, &thread))
            .unwrap();
        self.snapshot("edit 2");

        stranded
    }

    pub(crate) fn is_pinned(&self, snapshot: CommitId) -> bool {
        self.context
            .repo()
            .find_reference(&format!("refs/trunk/review-snapshots/{snapshot}"))
            .is_ok()
    }
}
