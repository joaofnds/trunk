use trunk_git::commit_id::CommitId;
use trunk_git::test_repo::{by, head_commit};

use crate::common::context::TestContext;

/// Ada wrote the change at second 1,000 and Lin committed it at second 2,000.
pub(super) fn commit_written_and_committed_by_two(
    context: &TestContext,
    message: &str,
) -> CommitId {
    let repo = context.repo();
    let parent = repo.find_commit(head_commit(&repo)).unwrap();

    repo.commit(
        None,
        &by("Ada", 1_000),
        &by("Lin", 2_000),
        message,
        &parent.tree().unwrap(),
        &[&parent],
    )
    .unwrap()
    .into()
}
