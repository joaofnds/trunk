use crate::common::context::TestContext;
use trunk_git::error::TrunkError;
use trunk_lib::operation::in_progress::OperationInfo;
use trunk_lib::operation::merge::{self, MergeBeginResult};
use trunk_lib::operation::rebase;

impl TestContext {
    pub fn get_operation_state(&self) -> OperationInfo {
        OperationInfo::read(&self.repo())
    }

    pub fn merge_continue(&self, message: &str) -> Result<(), TrunkError> {
        merge::conclude(&self.repo(), message)
    }

    pub fn merge_abort(&self) -> Result<(), TrunkError> {
        merge::abort(&self.repo())
    }

    pub fn rebase_continue(&self, message: Option<&str>) -> Result<(), TrunkError> {
        rebase::resume(&self.repo(), message)
    }

    pub fn rebase_skip(&self) -> Result<(), TrunkError> {
        rebase::skip(&self.repo())
    }

    pub fn rebase_abort(&self) -> Result<(), TrunkError> {
        rebase::abort(&self.repo())
    }

    pub fn merge_branch_begin(&self, branch: &str) -> Result<MergeBeginResult, TrunkError> {
        merge::start(&self.repo(), branch)
    }

    pub fn rebase_branch(&self, branch: &str) -> Result<(), TrunkError> {
        rebase::start(&self.repo(), branch)
    }
}
