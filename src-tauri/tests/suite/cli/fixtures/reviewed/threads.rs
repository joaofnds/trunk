use trunk_review::content_pin::ContentPin;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::threads;
use trunk_review::target::{Scope, Target};
use trunk_review::test_review::{self, Comment};

use crate::cli::fixtures::reviewed::Reviewed;

impl Reviewed {
    pub(crate) fn comment(&self, comment: Comment) -> ThreadId {
        self.comment_in(&self.sent, comment)
    }

    pub(crate) fn comment_in(&self, review: &ReviewId, comment: Comment) -> ThreadId {
        self.store
            .write(|tx| threads::insert(tx, review, comment.into(), 500))
            .unwrap()
    }

    pub(crate) fn mark_stale(&self, thread: &ThreadId) {
        test_review::mark_stale(&self.store, thread);
    }

    pub(crate) fn comment_on_the_first_line(&self) -> ThreadId {
        self.comment_on_the_current_file(
            "this constant needs a name",
            Scope::Lines,
            ContentPin {
                file_path: "a.txt".to_string(),
                block: "one".to_string(),
                ordinal: 0,
                start_line: 1,
                end_line: 1,
            },
        )
    }

    pub(crate) fn comment_on_the_whole_file(&self) -> ThreadId {
        self.comment_on_the_current_file(
            "split this file up",
            Scope::WholeFile,
            ContentPin {
                file_path: "a.txt".to_string(),
                block: "one\ntwo\nthree".to_string(),
                ordinal: 0,
                start_line: 1,
                end_line: 3,
            },
        )
    }

    fn comment_on_the_current_file(&self, text: &str, scope: Scope, pin: ContentPin) -> ThreadId {
        let excerpt = pin.block.clone();
        let comment = Comment::saying(text)
            .on(Target::CurrentFile { pin, scope })
            .quoting(&excerpt);

        self.comment(comment)
    }
}
