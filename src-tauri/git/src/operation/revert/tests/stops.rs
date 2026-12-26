use crate::commit_id::CommitId;
use crate::operation::conflict_stop::{ConflictStop, StoppedOperation};
use crate::operation::revert::RevertBeginResult;

pub(super) const fn stopped_at(commit: CommitId) -> RevertBeginResult {
    RevertBeginResult::Stopped(ConflictStop {
        operation: StoppedOperation::Revert,
        commit,
    })
}
