use trunk_git::commit_id::CommitId;
use trunk_review::anchor::Anchor;
use trunk_review::reviewdb::ids::{ReplyId, ThreadId};
use trunk_review::test_review::lines_of;

use crate::reviews::driver::ReviewDriver;

impl ReviewDriver<'_> {
    pub(crate) fn comment(&self) -> ThreadId {
        self.comment_quoting("a.txt", "");

        self.threads().remove(0).id
    }

    pub(crate) fn comment_quoting(&self, file: &str, excerpt: &str) {
        let anchor = Anchor {
            commit_oid: CommitId::repeating('0'),
            lines: lines_of(file, 1..=2),
        };

        self.add_thread("a comment", &anchor, excerpt).unwrap();
    }

    pub(crate) fn comment_an_agent_answers(&self) -> ReplyId {
        self.agent_reply(&self.comment(), "an answer")
    }

    pub(crate) fn only_reply_is_seen(&self) -> bool {
        self.threads()[0].replies[0].seen
    }
}
