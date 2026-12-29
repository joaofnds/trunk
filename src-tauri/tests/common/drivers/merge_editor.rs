use trunk_git::conflict_resolution::{MarkConfirmation, mark_resolved};
use trunk_git::error::TrunkError;
use trunk_lib::user_git;

use crate::common::context::TestContext;

impl TestContext {
    pub(crate) fn mark_resolved(&self, file: &str) -> Result<(), TrunkError> {
        let approved = MarkConfirmation::read(&self.repo(), &[file.into()])?;
        assert_eq!(
            approved.marked,
            Vec::new(),
            "resolution still contains conflict markers"
        );

        mark_resolved(&self.repo(), &approved.files, user_git::command)
    }
}
