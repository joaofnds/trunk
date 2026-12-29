use std::path::Path;

use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::test_repo::git;

use crate::reviewdb::snapshots::RepoSnapshots;
use crate::reviewdb::tests::fixtures::comments::draft;
use crate::snapshot::{SnapshotKind, pinned_snapshot_oids};
use crate::test_review::ReviewRepo;
use crate::{reviewdb, snapshot_pins};

pub(crate) const NO_PINS: [CommitId; 0] = [];

impl ReviewRepo {
    pub(crate) fn revision(&self) -> i64 {
        self.store.read(reviewdb::revision).unwrap()
    }

    pub(crate) fn autosave_a_draft(&self) {
        self.autosave(&draft("typing…"));
    }

    pub(crate) fn stage(&self) {
        self.stage_file("a.txt");
    }

    pub(crate) fn stage_file(&self, name: &str) {
        let repo = self.context.repo();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new(name)).unwrap();
        index.write().unwrap();
    }

    pub(crate) fn snapshot(&self, content: &str, now: i64) -> CommitId {
        self.edit(content);
        self.snapshot_kind(SnapshotKind::Workdir, now)
    }

    pub(crate) fn snapshot_kind(&self, kind: SnapshotKind, now: i64) -> CommitId {
        snapshot_pins::ensure(&self.store, &self.canonical, kind, now).unwrap()
    }

    pub(crate) fn latest_snapshots(&self) -> RepoSnapshots {
        self.store
            .read(|connection| reviewdb::snapshots::get(connection, &self.canonical))
            .unwrap()
    }

    pub(crate) fn snapshot_during_a_write(
        &self,
        content: &str,
        meanwhile: impl FnOnce(&rusqlite::Transaction) -> Result<(), TrunkError>,
    ) -> Result<CommitId, TrunkError> {
        self.edit(content);
        let repo = self.context.repo();
        let objects = repo.odb().unwrap();
        let read = git2::Oid::hash_object(git2::ObjectType::Blob, content.as_bytes()).unwrap();
        let other_process = reviewdb::open(self.context.data_dir()).unwrap();

        std::thread::scope(|scope| {
            let snapshot = other_process.write(|transaction| {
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
                meanwhile(transaction)?;

                Ok(snapshot)
            })?;

            snapshot.join().unwrap()
        })
    }

    pub(crate) fn recompute_stale(&self) -> usize {
        reviewdb::stale::recompute(&self.store, &self.canonical).unwrap()
    }

    pub(crate) fn recompute_refs(&self) -> usize {
        reviewdb::stale::recompute_refs(&self.store, &self.canonical).unwrap()
    }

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

    pub(crate) fn pins(&self) -> Vec<CommitId> {
        pinned_snapshot_oids(&self.context.repo())
            .unwrap()
            .into_iter()
            .map(CommitId::from)
            .collect()
    }

    pub(crate) fn is_pinned(&self, oid: CommitId) -> bool {
        self.pins().contains(&oid)
    }

    pub(crate) fn delete_ref(&self, oid: CommitId) {
        crate::snapshot::prune_snapshot_ref(&self.context.repo(), oid.oid()).unwrap();
    }

    pub(crate) fn forget(&self, oid: CommitId) {
        self.store
            .write(|transaction| reviewdb::pins::forget(transaction, &self.canonical, &[oid]))
            .unwrap();
    }

    pub(crate) fn is_recorded(&self, oid: CommitId) -> bool {
        self.store
            .read(|connection| reviewdb::pins::recorded(connection, &self.canonical, oid))
            .unwrap()
    }

    pub(crate) fn collect_garbage(&self) {
        git(
            self.context.repo_path(),
            &["gc", "--prune=now", "--aggressive"],
        );
    }

    pub(crate) fn has_commit(&self, oid: CommitId) -> bool {
        self.context.repo().find_commit(oid.oid()).is_ok()
    }
}
