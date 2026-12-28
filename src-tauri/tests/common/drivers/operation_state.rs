use trunk_git::error::TrunkError;
use trunk_git::operation::conflict_stop::Outcome;
use trunk_git::operation::in_progress::OperationKind;
use trunk_git::operation::integration::Integration;
use trunk_git::operation::merge::{self, MergeBeginResult};
use trunk_git::operation::rebase;
use trunk_git::ref_name::RefName;
use trunk_lib::user_git;

use crate::common::context::TestContext;

impl TestContext {
    pub(crate) fn operation_under_way(&self) -> Option<OperationKind> {
        OperationKind::under_way(&self.repo())
    }

    pub(crate) fn merge_continue(&self, message: &str) -> Result<(), TrunkError> {
        merge::conclude(&self.repo(), message, user_git::command)
    }

    pub(crate) fn merge_abort(&self) -> Result<(), TrunkError> {
        merge::abort(&self.repo(), user_git::command)
    }

    pub(crate) fn rebase_skip(&self) -> Result<Outcome, TrunkError> {
        rebase::skip(&self.repo(), user_git::command)
    }

    pub(crate) fn rebase_abort(&self) -> Result<(), TrunkError> {
        rebase::abort(&self.repo(), user_git::command)
    }

    pub(crate) fn merge_branch_begin(&self, branch: &str) -> Result<MergeBeginResult, TrunkError> {
        merge::start(&self.repo(), &RefName(branch.to_owned()), user_git::command)
    }

    pub(crate) fn rebase_branch(&self, branch: &str) -> Result<Integration, TrunkError> {
        rebase::start(&self.repo(), &RefName(branch.to_owned()), user_git::command)
    }
}
