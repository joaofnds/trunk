use std::path::{Path, PathBuf};

use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_review::content_pin::Selection;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::reviewdb::threads::Thread;
use trunk_review::snapshot::{SnapshotKind, pinned_snapshot_oids};
use trunk_review::submission::{CurrentFileComment, submit, submit_on_current_file};
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::anchored_threads::a_diff_thread_on;
use crate::reviewdb::fixtures::comments::{draft, submission};
use crate::reviewdb::fixtures::earlier_schema::upgraded_from_v8;
use crate::reviewdb::fixtures::stored::{only_review, only_thread};

pub(crate) const NO_PINS: [CommitId; 0] = [];

/// A repository with one committed file, `a.txt`, beside the store holding its reviews.
pub(crate) struct ReviewRepo {
    pub ctx: TestContext,
    pub store: reviewdb::Store,
    pub canonical: PathBuf,
}

impl ReviewRepo {
    pub(crate) fn new() -> Self {
        Self::holding("one")
    }

    /// A repository whose committed `a.txt` reads `content`.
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

    /// The same repository with its reviews in the store under `data_dir`, created when it is
    /// not there yet.
    pub(crate) fn storing_under(self, data_dir: &Path) -> Self {
        let store = reviewdb::open(data_dir).unwrap();

        Self { store, ..self }
    }

    /// How many times a review changed in the store.
    pub(crate) fn revision(&self) -> i64 {
        self.store.read(reviewdb::revision).unwrap()
    }

    pub(crate) fn comment(&self, text: &str) -> ThreadId {
        submit(&self.store, &self.canonical, submission(text), 1_000).unwrap()
    }

    pub(crate) fn autosave_a_draft(&self) {
        let unfinished = draft("typing…");
        reviewdb::drafts::autosave(&self.store, &self.canonical, &unfinished, 1_000).unwrap();
    }

    pub(crate) fn edit(&self, content: &str) {
        std::fs::write(self.ctx.repo_path().join("a.txt"), content).unwrap();
    }

    pub(crate) fn stage(&self) {
        let repo = self.ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("a.txt")).unwrap();
        index.write().unwrap();
    }

    /// Edit the file to `content` and snapshot the working tree, superseding the snapshot
    /// before it.
    pub(crate) fn snapshot(&self, content: &str, now: i64) -> CommitId {
        self.edit(content);
        self.snapshot_kind(SnapshotKind::Workdir, now)
    }

    pub(crate) fn snapshot_kind(&self, kind: SnapshotKind, now: i64) -> CommitId {
        snapshot_pins::ensure(&self.store, &self.canonical, kind, now).unwrap()
    }

    /// Edit the file to `content` and snapshot the working tree while another process
    /// writes `meanwhile` to the store. That process lets go of the store once the snapshot
    /// has read the file, or has given up waiting for the store.
    pub(crate) fn snapshot_during_a_write(
        &self,
        content: &str,
        meanwhile: impl FnOnce(&rusqlite::Transaction) -> Result<(), TrunkError>,
    ) -> Result<CommitId, TrunkError> {
        self.edit(content);
        let repo = self.ctx.repo();
        let objects = repo.odb().unwrap();
        let read = git2::Oid::hash_object(git2::ObjectType::Blob, content.as_bytes()).unwrap();
        let other_process = reviewdb::open(self.ctx.data_dir()).unwrap();

        std::thread::scope(|scope| {
            let snapshot = other_process.write(|tx| {
                let snapshot = scope.spawn(|| {
                    snapshot_pins::ensure(
                        &self.store,
                        &self.canonical,
                        SnapshotKind::Workdir,
                        1_000,
                    )
                });
                while !objects.exists(read) && !snapshot.is_finished() {
                    std::thread::yield_now();
                }
                meanwhile(tx)?;

                Ok(snapshot)
            })?;

            snapshot.join().unwrap()
        })
    }

    pub(crate) fn comment_on(&self, oid: CommitId, now: i64) -> ThreadId {
        submit(&self.store, &self.canonical, a_diff_thread_on(oid), now).unwrap()
    }

    /// Comment on lines `start` to `end` of the file as it reads now.
    pub(crate) fn comment_on_current_lines(&self, start: u32, end: u32) {
        let comment = CurrentFileComment {
            file_path: "a.txt".to_owned(),
            selection: Selection::Lines { start, end },
            text: "look at this".to_owned(),
            delivery: Delivery::Send,
        };

        submit_on_current_file(&self.store, &self.canonical, comment, 1_000).unwrap();
    }

    pub(crate) fn only_thread(&self) -> Thread {
        only_thread(&self.store, &self.canonical)
    }

    /// Bring every thread's stale marker up to date, and return how many threads changed.
    pub(crate) fn recompute_stale(&self) -> usize {
        reviewdb::stale::recompute(&self.store, &self.canonical).unwrap()
    }

    /// Wind the store back to what a v8 build left and open it as this build does.
    pub(crate) fn upgraded_from_v8(self) -> Self {
        let store = upgraded_from_v8(&self.ctx, self.store);

        Self { store, ..self }
    }

    pub(crate) fn delete_thread(&self, id: &ThreadId) {
        self.store
            .write(|tx| reviewdb::threads::delete(tx, &self.canonical, id))
            .unwrap();
    }

    pub(crate) fn delete_review(&self) {
        let id = only_review(&self.store, &self.canonical).id;
        self.store
            .write(|tx| reviewdb::reviews::delete(tx, &self.canonical, &id))
            .unwrap();
    }

    /// A snapshot that carried a thread and carries none now, so a sweep may reclaim it
    /// without waiting out the grace window.
    pub(crate) fn snapshot_with_a_deleted_thread(&self, content: &str, now: i64) -> CommitId {
        let oid = self.snapshot(content, now);
        let thread = self.comment_on(oid, now);
        self.delete_thread(&thread);
        oid
    }

    pub(crate) fn sweep(&self, now: i64) -> usize {
        self.try_sweep(now).unwrap()
    }

    pub(crate) fn try_sweep(&self, now: i64) -> Result<usize, TrunkError> {
        snapshot_pins::sweep(&self.store, &self.canonical, now)
    }

    /// The snapshots holding a keepalive ref, as git lists them.
    pub(crate) fn pins(&self) -> Vec<CommitId> {
        pinned_snapshot_oids(&self.ctx.repo())
            .unwrap()
            .into_iter()
            .map(CommitId::from)
            .collect()
    }

    pub(crate) fn is_pinned(&self, oid: CommitId) -> bool {
        self.pins().contains(&oid)
    }

    /// Delete the keepalive ref and leave its record, as another tool would.
    pub(crate) fn delete_ref(&self, oid: CommitId) {
        trunk_review::snapshot::prune_snapshot_ref(&self.ctx.repo(), oid.oid()).unwrap();
    }

    /// Delete the record and leave its ref, as a build older than the record would.
    pub(crate) fn forget(&self, oid: CommitId) {
        self.store
            .write(|tx| reviewdb::pins::forget(tx, &self.canonical, &[oid]))
            .unwrap();
    }

    pub(crate) fn is_recorded(&self, oid: CommitId) -> bool {
        self.store
            .read(|conn| reviewdb::pins::recorded(conn, &self.canonical, oid))
            .unwrap()
    }

    pub(crate) fn collect_garbage(&self) {
        let gc = std::process::Command::new("git")
            .args(["gc", "--prune=now", "--aggressive"])
            .current_dir(self.ctx.repo_path())
            .output()
            .unwrap();
        assert!(gc.status.success(), "git gc failed: {gc:?}");
    }

    pub(crate) fn has_commit(&self, oid: CommitId) -> bool {
        self.ctx.repo().find_commit(oid.oid()).is_ok()
    }
}
