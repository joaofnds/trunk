use trunk_git::error::TrunkError;
use trunk_git::operation::in_progress::OperationInfo;
use trunk_git::operation::merge::{self, MergeBeginResult};
use trunk_git::operation::rebase;
use trunk_git::ref_name::RefName;
use trunk_lib::user_git;

use crate::common::context::TestContext;

impl TestContext {
    pub(crate) fn get_operation_state(&self) -> OperationInfo {
        OperationInfo::read(&self.repo()).unwrap()
    }

    pub(crate) fn merge_continue(&self, message: &str) -> Result<(), TrunkError> {
        merge::conclude(&self.repo(), message, user_git::command)
    }

    pub(crate) fn merge_abort(&self) -> Result<(), TrunkError> {
        merge::abort(&self.repo(), user_git::command)
    }

    pub(crate) fn rebase_continue(&self, message: Option<&str>) -> Result<(), TrunkError> {
        rebase::resume(&self.repo(), message, user_git::command)
    }

    pub(crate) fn rebase_skip(&self) -> Result<(), TrunkError> {
        rebase::skip(&self.repo(), user_git::command)
    }

    pub(crate) fn rebase_abort(&self) -> Result<(), TrunkError> {
        rebase::abort(&self.repo(), user_git::command)
    }

    pub(crate) fn merge_branch_begin(&self, branch: &str) -> Result<MergeBeginResult, TrunkError> {
        merge::start(&self.repo(), &RefName(branch.to_owned()), user_git::command)
    }

    pub(crate) fn rebase_branch(&self, branch: &str) -> Result<(), TrunkError> {
        rebase::start(&self.repo(), &RefName(branch.to_owned()), user_git::command)
    }
}
