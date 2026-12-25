use crate::common::context::TestContext;
use trunk_git::error::TrunkError;
use trunk_lib::merge_editor::{self, Draft, MergeReadPurpose, MergeSides};

impl TestContext {
    pub(crate) fn get_merge_sides(&self, file: &str) -> Result<MergeSides, TrunkError> {
        MergeSides::read(&self.repo(), file, MergeReadPurpose::Editor)
    }

    pub(crate) fn can_take_sides(&self, file: &str) -> Result<bool, TrunkError> {
        merge_editor::can_take_sides(&self.repo(), file)
    }

    pub(crate) fn save_merge_result(&self, file: &str, content: &str) -> Result<(), TrunkError> {
        let expected = self
            .get_merge_sides(file)
            .map(|sides| sides.revision)
            .unwrap_or_default();
        self.save_merge_draft(file, content, &expected)
    }

    pub(crate) fn save_merge_draft(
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
