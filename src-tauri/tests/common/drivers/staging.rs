use trunk_git::error::TrunkError;
use trunk_git::staging;
use trunk_lib::user_git;

use crate::common::context::TestContext;

impl TestContext {
    pub(crate) fn stage_file(&self, file_path: &str) -> Result<(), TrunkError> {
        staging::stage_paths(&self.repo(), &[file_path.into()], user_git::command)
    }

    pub(crate) fn unstage_file(&self, file_path: &str) -> Result<(), TrunkError> {
        staging::unstage_paths(&self.repo(), &[file_path.into()])
    }
}
