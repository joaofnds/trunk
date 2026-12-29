use trunk_git::graph;
use trunk_review::follow::follow_while;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::test_review::Comment;

use crate::cli::fixtures::reviewed::Reviewed;

impl Reviewed {
    pub(crate) fn comment_on_the_fourth_line_of_head(&self) -> ThreadId {
        let head = self.context.id_of("HEAD");

        self.comment(Comment::saying("why four?").on_lines_in(head, "a.txt", 4..=4))
    }

    pub(crate) fn follow_rewritten_commits(&self) {
        let repo = self.context.repo();
        let graph = graph::capture(&repo).unwrap();

        follow_while(
            &self.store,
            &self.canonical,
            &repo,
            &graph.commits,
            500,
            || true,
        )
        .unwrap();
    }
}
