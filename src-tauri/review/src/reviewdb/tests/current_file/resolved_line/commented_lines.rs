use crate::test_review::ReviewRepo;

pub(super) fn repo_with_a_comment_on_bravo() -> ReviewRepo {
    let repo = ReviewRepo::holding("alpha\nbravo\ncharlie\n");
    repo.comment_on_current_lines(2..=2);

    repo
}

pub(super) fn line_and_marker(repo: &ReviewRepo) -> (Option<u32>, bool) {
    let thread = repo.only_thread();
    (thread.resolved_start_line, thread.stale)
}
