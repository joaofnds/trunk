use trunk_git::commit_id::CommitId;
use trunk_git::test_repo::git;
use trunk_lib::commands::review::RenderedThread;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::submission::submit;
use trunk_review::test_review::Comment;

use crate::common::context::TestContext;
use crate::common::rendered_threads::rendered_threads;
use crate::reviews::fixtures::stored::Stored;

impl Stored {
    pub(crate) fn behind_upstream() -> Self {
        Self::over(
            TestContext::builder()
                .with_a_commit_behind_upstream("a.txt")
                .build(),
        )
    }

    /// On the line `local adds four` added.
    pub(crate) fn comment_on_the_fourth_line(&self, commit: CommitId) -> ThreadId {
        let comment = Comment::saying("why four?").on_lines_in(commit, "a.txt", 4..=4);

        submit(&self.store, &self.canonical, comment.into(), 1_000).unwrap()
    }

    pub(crate) fn pull_with_rebase(&self) {
        git(self.context.repo_path(), &["pull", "--rebase", "--quiet"]);
    }

    /// Comments on the local commit and pulls with rebase in a terminal, returning
    /// the commit that left the graph. The comment gives the next publication's
    /// follow a thread to move, so the follow a test waits out has real work.
    pub(crate) fn pull_with_rebase_after_a_comment(&self) -> CommitId {
        let written_on = self.context.id_of("HEAD");
        self.comment_on_the_fourth_line(written_on);
        self.pull_with_rebase();

        written_on
    }

    pub(crate) fn commit_of(&self, thread: &ThreadId) -> CommitId {
        self.rendered(thread).anchor.unwrap().commit_oid
    }

    pub(crate) fn is_stale(&self, thread: &ThreadId) -> bool {
        self.rendered(thread).stale
    }

    fn rendered(&self, thread: &ThreadId) -> RenderedThread {
        rendered_threads(&self.store, &self.canonical, None)
            .unwrap()
            .into_iter()
            .find(|rendered| rendered.id == *thread)
            .unwrap()
    }
}
