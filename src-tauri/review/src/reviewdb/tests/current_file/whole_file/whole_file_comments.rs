use crate::content_pin::Selection;
use crate::reviewdb::threads::Thread;
use crate::test_review::ReviewRepo;

pub(super) fn a_comment_on_all_of(contents: &str) -> ReviewRepo {
    let repo = ReviewRepo::holding(contents);
    repo.comment_on_current_file("a.txt", Selection::WholeFile)
        .unwrap();

    repo
}

pub(super) fn thread_after_edit(before: &str, after: &str) -> Thread {
    let repo = a_comment_on_all_of(before);
    repo.edit(after);

    repo.recompute_stale();

    repo.only_thread()
}
