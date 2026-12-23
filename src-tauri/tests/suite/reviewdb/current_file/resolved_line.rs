//! A thread's line and its stale marker are one condition, because the frontend draws a
//! comment inside the file from the line alone.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;

use crate::reviewdb::fixtures::review_repo::ReviewRepo;

fn repo_with_a_comment_on_bravo() -> ReviewRepo {
    let repo = ReviewRepo::holding("alpha\nbravo\ncharlie\n");
    repo.comment_on_current_lines(2, 2);
    repo
}

fn line_and_marker(repo: &ReviewRepo) -> (Option<u32>, bool) {
    let thread = repo.only_thread();
    (thread.resolved_start_line, thread.stale)
}

#[test]
fn a_recompute_over_an_unchanged_file_leaves_the_submitted_line_alone() {
    let repo = repo_with_a_comment_on_bravo();

    let changed = repo.recompute_stale();

    assert_eq!(changed, 0);
    assert_eq!(line_and_marker(&repo), (Some(2), false));
}

#[test]
fn losing_the_pinned_block_clears_the_resolved_line() {
    let repo = repo_with_a_comment_on_bravo();
    repo.edit("alpha\ncharlie\n");

    repo.recompute_stale();

    assert_eq!(line_and_marker(&repo), (None, true));
}

#[test]
fn restoring_the_pinned_block_restores_the_resolved_line() {
    let repo = repo_with_a_comment_on_bravo();
    repo.edit("alpha\ncharlie\n");
    repo.recompute_stale();
    repo.edit("alpha\nbravo\ncharlie\n");

    repo.recompute_stale();

    assert_eq!(line_and_marker(&repo), (Some(2), false));
}

/// The marker is stored, so one refused read would otherwise tell every later reader
/// that code nobody touched is gone.
#[test]
fn a_pinned_file_that_will_not_read_keeps_its_threads_marker_and_line() {
    let repo = repo_with_a_comment_on_bravo();
    let file = repo.ctx.repo_path().join("a.txt");
    std::fs::set_permissions(file, Permissions::from_mode(0o000)).unwrap();

    let changed = repo.recompute_stale();

    assert_eq!(changed, 0);
    assert_eq!(line_and_marker(&repo), (Some(2), false));
}
