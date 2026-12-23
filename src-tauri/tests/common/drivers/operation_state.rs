use crate::common::context::TestContext;
use trunk_git::error::TrunkError;
use trunk_lib::commands::operation_state;
use trunk_lib::commands::operation_state::MergeBeginResult;
use trunk_lib::commands::operation_state::OperationInfo;

impl TestContext {
    pub fn get_operation_state(&self) -> Result<OperationInfo, TrunkError> {
        operation_state::get_operation_state_inner(self.path(), self.state_map())
    }

    pub fn merge_continue(&self, message: Option<&str>) -> Result<(), TrunkError> {
        operation_state::merge_continue_inner(self.path(), message, self.state_map())
    }

    pub fn merge_abort(&self) -> Result<(), TrunkError> {
        operation_state::merge_abort_inner(self.path(), self.state_map())
    }

    pub fn rebase_continue(&self, message: Option<&str>) -> Result<(), TrunkError> {
        operation_state::rebase_continue_inner(self.path(), message, self.state_map())
    }

    pub fn rebase_skip(&self) -> Result<(), TrunkError> {
        operation_state::rebase_skip_inner(self.path(), self.state_map())
    }

    pub fn rebase_abort(&self) -> Result<(), TrunkError> {
        operation_state::rebase_abort_inner(self.path(), self.state_map())
    }

    pub fn merge_branch_begin(&self, branch: &str) -> Result<MergeBeginResult, TrunkError> {
        operation_state::merge_branch_begin_inner(self.path(), branch, self.state_map())
    }

    pub fn rebase_branch(&self, branch: &str) -> Result<(), TrunkError> {
        operation_state::rebase_branch_inner(self.path(), branch, self.state_map())
    }
}
