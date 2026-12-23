use trunk_review::reviewdb::stale;

use crate::reviewdb::fixtures::anchored_threads::a_repo_with_a_pinned_block;
use crate::reviewdb::fixtures::stored::only_thread;

#[test]
fn a_current_file_thread_whose_block_left_the_file_is_stale() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "one\nthree\n").unwrap();
    let changed = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(changed, 1, "the thread's value must change");
    assert!(
        only_thread(&store, &canonical).stale,
        "a pinned block that occurs nowhere in the file is stale",
    );
}

#[test]
fn a_current_file_thread_whose_block_is_still_there_is_not_stale() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "zero\none\ntwo\nthree\n").unwrap();
    stale::recompute(&store, &canonical).unwrap();

    let thread = only_thread(&store, &canonical);
    assert!(
        !thread.stale,
        "inserting lines above the anchor is an edit elsewhere, not staleness",
    );
    assert_eq!(
        thread.resolved_start_line,
        Some(3),
        "the backend resolves the line the block moved to, so the frontend never searches",
    );
}

#[test]
fn a_current_file_thread_on_a_worktree_symlink_is_stale() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "PINNED_BLOCK\n", "PINNED_BLOCK", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("secret.env"), "PINNED_BLOCK\n").unwrap();
    std::fs::remove_file(ctx.repo_path().join("a.txt")).unwrap();
    std::os::unix::fs::symlink("secret.env", ctx.repo_path().join("a.txt")).unwrap();

    let changed = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(changed, 1);
    assert!(only_thread(&store, &canonical).stale);
}

#[test]
fn a_current_file_thread_below_a_symlinked_parent_is_stale() {
    let (ctx, store) =
        a_repo_with_a_pinned_block("alias/private", "PINNED_BLOCK\n", "PINNED_BLOCK", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::remove_file(ctx.repo_path().join("alias/private")).unwrap();
    std::fs::remove_dir(ctx.repo_path().join("alias")).unwrap();
    std::fs::write(ctx.repo_path().join(".git/private"), "PINNED_BLOCK\n").unwrap();
    std::os::unix::fs::symlink(".git", ctx.repo_path().join("alias")).unwrap();

    let changed = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(changed, 1);
    assert!(only_thread(&store, &canonical).stale);
}

#[test]
fn removing_only_the_index_entry_keeps_a_matching_current_file_thread_fresh() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "PINNED_BLOCK\n", "PINNED_BLOCK", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let repo = git2::Repository::open(ctx.repo_path()).unwrap();
    let mut index = repo.index().unwrap();
    index.remove_path(std::path::Path::new("a.txt")).unwrap();
    index.write().unwrap();

    stale::recompute(&store, &canonical).unwrap();

    assert!(!only_thread(&store, &canonical).stale);
}

/// The ratified bend of criterion 9. The anchored occurrence is deleted, a
/// byte-identical twin survives, and no marker is raised.
#[test]
fn deleting_the_anchored_occurrence_with_a_twin_alive_raises_no_marker() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "dup\nother\ndup\n", "dup", 1);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "dup\nother\n").unwrap();
    stale::recompute(&store, &canonical).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "a byte-identical surviving twin raises no marker — user-ratified 2026-08-12",
    );
}

#[test]
fn deleting_an_earlier_twin_raises_no_marker() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "dup\nother\ndup\n", "dup", 1);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "other\ndup\n").unwrap();
    stale::recompute(&store, &canonical).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "deleting a twin above the anchor is an edit elsewhere, not staleness",
    );
}

#[test]
fn a_current_file_thread_whose_file_was_deleted_is_stale() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::remove_file(ctx.repo_path().join("a.txt")).unwrap();
    stale::recompute(&store, &canonical).unwrap();

    let thread = only_thread(&store, &canonical);
    assert!(
        thread.stale,
        "no file means no content, and no content is stale"
    );
    assert_eq!(
        thread.cached_excerpt.as_deref(),
        Some("two"),
        "a stale thread still renders from its excerpt in the panel",
    );
}

/// The pin is a store row, so a fresh process reads it back on the same lines.
/// Closing and reopening the store is what a restart is, from the thread's side.
/// NUL is valid UTF-8, so a strict decode alone keeps this thread fresh at a
/// line the current-file view has no row for. The view's rule is the one that
/// decides whether a file has lines at all, so the recompute reads by it too.
#[test]
fn a_current_file_thread_whose_file_turned_binary_is_stale() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), b"\0\ntwo\n").unwrap();
    stale::recompute(&store, &canonical).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "the block still occurs, but the view shows this file as binary with no line to carry a comment",
    );
}

/// A rename leaves nothing at the pinned path, so it collapses to the same rule
/// as a deletion: no content, no match, stale. No rename detection is needed.
#[test]
fn a_current_file_thread_whose_file_was_renamed_is_stale() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::rename(ctx.repo_path().join("a.txt"), ctx.repo_path().join("b.txt")).unwrap();
    stale::recompute(&store, &canonical).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "a rename leaves the pinned path empty, which is the same as a deletion",
    );
}

/// The marker clears the moment the content comes back — the spec's own
/// branch-switch example, which is what separates content staleness from
/// snapshot supersession.
#[test]
fn the_marker_clears_when_the_block_returns() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "one\nthree\n").unwrap();
    stale::recompute(&store, &canonical).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "one\ntwo\nthree\n").unwrap();
    let changed = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(changed, 1);
    assert!(
        !only_thread(&store, &canonical).stale,
        "undoing the edit brings the block back and the marker clears",
    );
}
