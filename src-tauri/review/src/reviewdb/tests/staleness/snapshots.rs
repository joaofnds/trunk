use crate::reviewdb::{self, stale};

use crate::repository_manifest::repository_manifest;
use crate::reviewdb::tests::fixtures::anchored_threads::{
    a_thread_on_a_workdir_snapshot, a_thread_on_an_index_snapshot,
};
use crate::reviewdb::tests::fixtures::review_writer::writing_elsewhere;
use crate::reviewdb::tests::fixtures::stored::only_thread;

#[test]
fn a_thread_on_a_superseded_snapshot_goes_stale_when_the_file_changes() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("this line is wrong");
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    let changed = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(changed, 1, "the superseded thread must change value");
    assert!(
        only_thread(&store, &canonical).stale,
        "a comment on working-tree code the user has since edited is stale, and no \
         gesture advanced the stored snapshot pointer in between",
    );
}

#[test]
fn a_thread_on_the_current_snapshot_stays_fresh() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("still true");
    let canonical = ctx.repo_path().canonicalize().unwrap();

    let changed = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(
        changed, 0,
        "an unchanged repo gives the poll nothing to hear"
    );
    assert!(!only_thread(&store, &canonical).stale);
}

#[test]
fn a_pass_with_nothing_to_change_waits_for_no_other_writer() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("still true");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let _writer = writing_elsewhere(&ctx);

    let changed = stale::recompute(&store, &canonical);

    assert_eq!(changed, Ok(0));
}

#[test]
fn a_pass_over_the_refs_with_nothing_to_change_waits_for_no_other_writer() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("still true");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let _writer = writing_elsewhere(&ctx);

    let changed = stale::recompute_refs(&store, &canonical);

    assert_eq!(changed, Ok(0));
}

#[test]
fn a_thread_going_stale_announces_the_store_moved() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("this line is wrong");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    let before = store.read(reviewdb::revision).unwrap();

    stale::recompute(&store, &canonical).unwrap();

    assert!(store.read(reviewdb::revision).unwrap() > before);
}

#[test]
fn unchanged_snapshot_recomputation_leaves_the_repository_untouched() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("still true");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let before = repository_manifest(ctx.repo_path());

    let first = stale::recompute(&store, &canonical).unwrap();
    let second = stale::recompute(&store, &canonical).unwrap();

    assert_eq!((first, second), (0, 0));
    assert_eq!(repository_manifest(ctx.repo_path()), before);
}

#[test]
fn a_matching_staged_index_keeps_a_snapshot_fresh_while_the_worktree_differs() {
    let (ctx, store) = a_thread_on_an_index_snapshot("still staged");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "worktree").unwrap();
    let before = repository_manifest(ctx.repo_path());

    let changed = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(changed, 0);
    assert!(!only_thread(&store, &canonical).stale);
    assert_eq!(repository_manifest(ctx.repo_path()), before);
}

#[test]
fn a_staged_snapshot_goes_stale_when_neither_index_nor_worktree_matches() {
    let (ctx, store) = a_thread_on_an_index_snapshot("no longer staged");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "new index").unwrap();
    let repo = ctx.repo();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("a.txt")).unwrap();
    index.write().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "worktree").unwrap();
    let before = repository_manifest(ctx.repo_path());

    let changed = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(changed, 1);
    assert!(only_thread(&store, &canonical).stale);
    assert_eq!(repository_manifest(ctx.repo_path()), before);
}

#[test]
fn reverting_worktree_content_clears_a_snapshot_stale_marker_without_writing_the_repository() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("watch this");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "changed").unwrap();
    let changed_manifest = repository_manifest(ctx.repo_path());

    let raised = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(raised, 1);
    assert!(only_thread(&store, &canonical).stale);
    assert_eq!(repository_manifest(ctx.repo_path()), changed_manifest);

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let reverted_manifest = repository_manifest(ctx.repo_path());

    let cleared = stale::recompute(&store, &canonical).unwrap();

    assert_eq!(cleared, 1);
    assert!(!only_thread(&store, &canonical).stale);
    assert_eq!(repository_manifest(ctx.repo_path()), reverted_manifest);
}
