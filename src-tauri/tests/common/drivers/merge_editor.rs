use crate::common::context::TestContext;
use trunk_git::error::TrunkError;
use trunk_lib::merge_editor::{self, Draft, MarkConfirmation, MergeReadPurpose, MergeSides};

impl TestContext {
    pub fn mark_resolved(&self, file: &str) -> Result<(), TrunkError> {
        let approved = MarkConfirmation::read(&self.repo(), &[file.to_owned()])?;
        assert_eq!(
            approved.marked,
            Vec::<String>::new(),
            "resolution still contains conflict markers"
        );
        merge_editor::mark_resolved(&self.repo(), &approved.files)
    }

    pub fn get_merge_sides(&self, file: &str) -> Result<MergeSides, TrunkError> {
        MergeSides::read(&self.repo(), file, MergeReadPurpose::Editor)
    }

    pub fn save_merge_result(&self, file: &str, content: &str) -> Result<(), TrunkError> {
        let expected = self
            .get_merge_sides(file)
            .map(|sides| sides.revision)
            .unwrap_or_default();
        self.save_merge_draft(file, content, &expected)
    }

    pub fn save_merge_draft(
        &self,
        file: &str,
        content: &str,
        revision: &str,
    ) -> Result<(), TrunkError> {
        let draft = Draft {
            text: content,
            revision,
        };
        merge_editor::save(&self.repo(), file, draft)
    }
}
