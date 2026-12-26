use crate::common::context::TestContext;
use trunk_git::error::TrunkError;
use trunk_git::repository;

impl TestContext {
    pub(crate) fn validate_and_open(&self) -> Result<git2::Repository, TrunkError> {
        repository::validate_and_open(self.repo_path())
    }
}
