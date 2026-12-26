use trunk_git::branch::{self, DeletedBranch};
use trunk_git::error::TrunkError;
use trunk_lib::commands::branches::RefsResponse;
use trunk_lib::user_git;

use crate::common::context::TestContext;

impl TestContext {
    pub(crate) fn list_refs(&self) -> Result<RefsResponse, TrunkError> {
        self.state_map.list_refs(&self.path).map(RefsResponse::from)
    }

    pub(crate) fn checkout_branch(&self, name: &str) -> Result<(), TrunkError> {
        branch::check_out(&self.repo(), &name.parse()?, user_git::command)
    }

    pub(crate) fn create_branch(
        &self,
        name: &str,
        from_oid: Option<&str>,
    ) -> Result<(), TrunkError> {
        branch::create(
            &self.repo(),
            name,
            from_oid.map(str::parse).transpose()?,
            user_git::command,
        )
    }

    pub(crate) fn delete_branch(&self, name: &str) -> Result<DeletedBranch, TrunkError> {
        branch::delete(
            &self.repo(),
            &name.parse()?,
            &self.state_map.canonical_locations(),
            &self.deletions,
        )
    }
}
