use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::git_process::on_path;
use crate::operation::conflict_stop::{ConflictStop, StoppedOperation};
use crate::operation::merge::{MergeBeginResult, start};
use crate::ref_name::RefName;
use crate::test_repo::TestRepository;

pub(super) fn begin(
    repository: &TestRepository,
    branch: &str,
) -> Result<MergeBeginResult, TrunkError> {
    start(&repository.repo(), &RefName(branch.to_owned()), on_path)
}

pub(super) fn ready(message: &str) -> MergeBeginResult {
    MergeBeginResult::Ready {
        message: message.to_owned(),
    }
}

pub(super) fn stopped_on(branch_tip: CommitId) -> MergeBeginResult {
    MergeBeginResult::Stopped(ConflictStop {
        operation: StoppedOperation::Merge,
        commit: branch_tip,
    })
}
