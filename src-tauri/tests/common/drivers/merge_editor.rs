use crate::common::context::TestContext;
use trunk_git::error::TrunkError;
use trunk_lib::merge_editor::{self, MarkConfirmation};

impl TestContext {
    pub(crate) fn mark_resolved(&self, file: &str) -> Result<(), TrunkError> {
        let approved = MarkConfirmation::read(&self.repo(), &[file.to_owned()])?;
        assert_eq!(
            approved.marked,
            Vec::<String>::new(),
            "resolution still contains conflict markers"
        );
        merge_editor::mark_resolved(&self.repo(), &approved.files)
    }
}
