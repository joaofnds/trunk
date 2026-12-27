use trunk_git::commit_id::CommitId;

use crate::content_pin::ContentPin;
use crate::snapshot::SnapshotKind;
use crate::target::{Scope, Target};
use crate::test_context::TestContext;
use crate::test_review::{Comment, ReviewRepo, run_of};

/// A sweep clock past every test's mint time plus the in-flight grace window,
/// so a test that wants the grace window's protection asks for it explicitly.
pub(crate) const SWEEP_NOW: i64 = 10_000 + crate::reviewdb::pins::IN_FLIGHT_GRACE_SECS;

pub(crate) fn a_thread_on_a_workdir_snapshot() -> (ReviewRepo, CommitId) {
    let repo = ReviewRepo::new();
    let snapshot = repo.snapshot("edited", 1_000);
    repo.comment_on(snapshot, 1_000);

    (repo, snapshot)
}

pub(crate) fn a_thread_on_an_index_snapshot() -> ReviewRepo {
    let repo = ReviewRepo::holding("committed");
    repo.edit("staged");
    repo.stage();
    let snapshot = repo.snapshot_kind(SnapshotKind::Index, 1_000);
    repo.comment_on(snapshot, 1_000);

    repo
}

pub(crate) fn a_thread_on_the_uncommitted_changes_as_a_whole() -> ReviewRepo {
    let repo = ReviewRepo::new();
    let snapshot = repo.snapshot("edited", 1_000);
    let note = Comment::saying("split this up").on(Target::Commit(snapshot));
    repo.submit(note, 1_000);

    repo
}

pub(crate) fn a_repo_with_a_pinned_block(
    path: &str,
    contents: &str,
    block: &str,
    ordinal: u32,
) -> ReviewRepo {
    let repo = ReviewRepo::over(
        TestContext::builder()
            .with_file(path, contents)
            .with_commit("c1")
            .build(),
    );
    let pin = ContentPin {
        file_path: path.into(),
        block: block.into(),
        ordinal,
        span: run_of(1..=1).into(),
    };
    let comment = Comment::saying("look at this")
        .on(Target::CurrentFile {
            pin,
            scope: Scope::Lines,
        })
        .quoting(block);
    repo.submit(comment, 1_000);

    repo
}
