use crate::reviewdb::tests::fixtures::anchored_threads::a_repo_with_a_pinned_block;
use crate::test_review::ReviewRepo;

pub(super) fn a_comment_on_two() -> ReviewRepo {
    a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0)
}
