use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::operation::interactive_rebase::{RebasePreviewTarget, RebaseTodo};
use crate::ref_name::RefName;
use crate::test_repo::TestRepository;

/// The list opened on `commit`, which starts with it.
pub(in super::super) fn list_from(
    repository: &TestRepository,
    commit: CommitId,
) -> Result<RebaseTodo, TrunkError> {
    RebaseTodo::read(
        &repository.repo(),
        &RebasePreviewTarget::Commit { oid: commit },
    )
}

/// The list opened on `branch`, which starts after the commit the two branches share.
pub(in super::super) fn list_since(
    repository: &TestRepository,
    branch: &str,
) -> Result<RebaseTodo, TrunkError> {
    RebaseTodo::read(
        &repository.repo(),
        &RebasePreviewTarget::Branch {
            ref_name: RefName(branch.to_owned()),
        },
    )
}

pub(in super::super) fn summaries_of(todo: &RebaseTodo) -> Vec<&str> {
    todo.items
        .iter()
        .map(|item| item.summary.as_str())
        .collect()
}
