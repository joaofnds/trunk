use trunk_git::commit_id::CommitId;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::test_review::Comment;

pub(crate) fn comment_on(commit: CommitId) -> NewThread {
    Comment::saying("about the commit")
        .on_lines_in(commit, "a.txt", 1..=1)
        .into()
}
