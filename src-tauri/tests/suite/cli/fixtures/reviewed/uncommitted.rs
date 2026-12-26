use trunk_git::commit_id::CommitId;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::reviewdb::stale;
use trunk_review::snapshot::SnapshotKind;
use trunk_review::snapshot_pins;
use trunk_review::test_review::Comment;

use crate::cli::fixtures::reviewed::Reviewed;

impl Reviewed {
    pub(crate) fn comment_on_an_uncommitted_line(&self) -> ThreadId {
        let snapshot = self.snapshot("edited");

        self.comment(
            Comment::saying("this uncommitted line is wrong")
                .on_lines_in(snapshot, "a.txt", 1..=1)
                .quoting("edited"),
        )
    }

    /// Edits the file and lets the window find which threads went stale.
    pub(crate) fn edit_and_recheck(&self, content: &str) {
        self.snapshot(content);

        stale::recompute(&self.store, &self.canonical).unwrap();
    }

    fn snapshot(&self, content: &str) -> CommitId {
        self.ctx.write("a.txt", content);

        snapshot_pins::ensure(&self.store, &self.canonical, SnapshotKind::Workdir, 500).unwrap()
    }
}
