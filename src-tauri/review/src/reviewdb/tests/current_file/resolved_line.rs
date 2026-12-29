mod commented_lines;

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;

use commented_lines::{line_and_marker, repo_with_a_comment_on_bravo};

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

#[test]
fn a_pinned_file_that_will_not_read_keeps_its_threads_marker_and_line() {
    let repo = repo_with_a_comment_on_bravo();
    let file = repo.context.repo_path().join("a.txt");
    std::fs::set_permissions(file, Permissions::from_mode(0o000)).unwrap();

    let changed = repo.recompute_stale();

    assert_eq!(changed, 0);
    assert_eq!(line_and_marker(&repo), (Some(2), false));
}
