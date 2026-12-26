use trunk_git::test_repo::replace_with_a_link;

use crate::reviewdb::tests::fixtures::anchored_threads::a_repo_with_a_pinned_block;
use crate::reviewdb::tests::fixtures::links::link_the_folder_into_git;
use crate::test_review::ReviewRepo;

fn a_comment_on_two() -> ReviewRepo {
    a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0)
}

#[test]
fn a_thread_whose_block_left_the_file_is_stale() {
    let repo = a_comment_on_two();
    repo.edit("one\nthree\n");

    let changed = repo.recompute_stale();

    assert_eq!(changed, 1);
    assert!(repo.only_thread().stale);
}

#[test]
fn a_thread_whose_block_moved_down_is_fresh_on_its_new_line() {
    let repo = a_comment_on_two();
    repo.edit("zero\none\ntwo\nthree\n");

    repo.recompute_stale();

    let thread = repo.only_thread();
    assert!(!thread.stale);
    assert_eq!(thread.resolved_start_line, Some(3));
}

#[test]
fn a_thread_on_a_worktree_symlink_is_stale() {
    let repo = a_repo_with_a_pinned_block("a.txt", "PINNED_BLOCK\n", "PINNED_BLOCK", 0);
    repo.ctx.write("secret.env", "PINNED_BLOCK\n");
    replace_with_a_link(&repo.ctx.repo(), "a.txt", "secret.env");

    let changed = repo.recompute_stale();

    assert_eq!(changed, 1);
    assert!(repo.only_thread().stale);
}

#[test]
fn a_thread_below_a_symlinked_parent_is_stale() {
    let repo = a_repo_with_a_pinned_block("alias/private", "PINNED_BLOCK\n", "PINNED_BLOCK", 0);
    link_the_folder_into_git(&repo, "PINNED_BLOCK\n");

    let changed = repo.recompute_stale();

    assert_eq!(changed, 1);
    assert!(repo.only_thread().stale);
}

#[test]
fn removing_only_the_index_entry_keeps_a_matching_thread_fresh() {
    let repo = a_repo_with_a_pinned_block("a.txt", "PINNED_BLOCK\n", "PINNED_BLOCK", 0);
    repo.untrack();

    repo.recompute_stale();

    assert!(!repo.only_thread().stale);
}

#[test]
fn deleting_the_anchored_occurrence_with_a_twin_alive_raises_no_marker() {
    let repo = a_repo_with_a_pinned_block("a.txt", "dup\nother\ndup\n", "dup", 1);
    repo.edit("dup\nother\n");

    repo.recompute_stale();

    assert!(!repo.only_thread().stale);
}

#[test]
fn deleting_an_earlier_twin_raises_no_marker() {
    let repo = a_repo_with_a_pinned_block("a.txt", "dup\nother\ndup\n", "dup", 1);
    repo.edit("other\ndup\n");

    repo.recompute_stale();

    assert!(!repo.only_thread().stale);
}

#[test]
fn a_thread_whose_file_was_deleted_is_stale_and_keeps_its_excerpt() {
    let repo = a_comment_on_two();
    std::fs::remove_file(repo.ctx.repo_path().join("a.txt")).unwrap();

    repo.recompute_stale();

    let thread = repo.only_thread();
    assert!(thread.stale);
    assert_eq!(thread.cached_excerpt.as_deref(), Some("two"));
}

/// NUL is valid UTF-8, so a strict decode alone keeps this thread fresh at a
/// line the current-file view has no row for. The view's rule is the one that
/// decides whether a file has lines at all, so the recompute reads by it too.
#[test]
fn a_thread_whose_file_turned_binary_is_stale() {
    let repo = a_comment_on_two();
    repo.ctx.write("a.txt", b"\0\ntwo\n");

    repo.recompute_stale();

    assert!(repo.only_thread().stale);
}

#[test]
fn a_thread_whose_file_was_renamed_is_stale() {
    let repo = a_comment_on_two();
    let root = repo.ctx.repo_path();
    std::fs::rename(root.join("a.txt"), root.join("b.txt")).unwrap();

    repo.recompute_stale();

    assert!(repo.only_thread().stale);
}

#[test]
fn the_marker_clears_when_the_block_returns() {
    let repo = a_comment_on_two();
    repo.edit("one\nthree\n");
    repo.recompute_stale();
    repo.edit("one\ntwo\nthree\n");

    let changed = repo.recompute_stale();

    assert_eq!(changed, 1);
    assert!(!repo.only_thread().stale);
}
