use std::ops::RangeInclusive;

use trunk_git::error::TrunkError;
use trunk_git::test_repo::git;

use crate::content_pin::{ContentPin, Selection};
use crate::delivery::Delivery;
use crate::reviewdb::ids::ThreadId;
use crate::submission::{CurrentFileComment, submit_on_current_file};
use crate::test_review::{ReviewRepo, run_of};

impl ReviewRepo {
    pub(crate) fn comment_on_current_file(
        &self,
        file_path: &str,
        selection: Selection,
    ) -> Result<ThreadId, TrunkError> {
        let comment = CurrentFileComment {
            file_path: file_path.to_owned(),
            selection,
            text: "look at this".to_owned(),
            delivery: Delivery::Send,
        };

        submit_on_current_file(&self.store, &self.canonical, comment, 1_000)
    }

    pub(crate) fn comment_on_current_lines(&self, lines: RangeInclusive<u32>) {
        self.comment_on_current_file("a.txt", Selection::Lines(run_of(lines)))
            .unwrap();
    }

    pub(crate) fn only_pin(&self) -> ContentPin {
        let thread = self.only_thread();

        thread.target.content_pin().cloned().expect("a content pin")
    }

    pub(crate) fn untrack(&self) {
        git(
            self.context.repo_path(),
            &["rm", "--cached", "--quiet", "a.txt"],
        );
    }
}
