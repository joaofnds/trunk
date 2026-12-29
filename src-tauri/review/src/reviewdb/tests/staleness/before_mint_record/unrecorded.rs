use trunk_git::commit_id::CommitId;

use crate::reviewdb::drafts;
use crate::reviewdb::drafts::Draft;
use crate::reviewdb::tests::fixtures::comments::draft;
use crate::snapshot;
use crate::snapshot::SnapshotKind;
use crate::test_review::ReviewRepo;

pub(super) fn unrecorded_snapshot(repo: &ReviewRepo) -> CommitId {
    repo.edit("edited");

    snapshot::current(&repo.context.repo(), SnapshotKind::Workdir, None)
        .unwrap()
        .into()
}

pub(super) fn save_a_draft_on(repo: &ReviewRepo, oid: CommitId) {
    let drafted = Draft {
        commit_oid: Some(oid),
        ..draft("half typed")
    };
    drafts::autosave(&repo.store, &repo.canonical, &drafted, 1_000).unwrap();
}
