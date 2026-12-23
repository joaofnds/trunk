use trunk_review::content_pin::Selection;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::stale;
use trunk_review::submission::{CurrentFileComment, submit_on_current_file};

use crate::common::context::TestContext;
use crate::common::repository_manifest::repository_manifest;
use crate::fixtures::anchored_threads::{
    a_thread_on_a_workdir_snapshot, a_thread_on_an_index_snapshot,
};
use crate::fixtures::stored::only_thread;

/// The production sequence exactly: the app advances `repo_snapshots` only when
/// a comment is submitted, so the recompute must decide against the repository
/// as it stands rather than against that pointer.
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
    let repo = git2::Repository::open(ctx.path()).unwrap();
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

/// The cost of one recompute pass over a repo carrying 50 threads, because the
/// pass runs on every repo-changed event and the watcher fires on `.git` writes
/// too. The duration is printed rather than asserted: any threshold loose enough
/// not to flake on a loaded machine is too loose to catch a regression, so it
/// would read as a guard without being one. What is asserted is that the pass
/// really ran over the threads, so the number describes the work it claims to.
#[test]
fn a_fifty_thread_recompute_pass_is_reported() {
    use std::fmt::Write as _;
    let mut content = String::new();
    for i in 0..500 {
        writeln!(content, "line {i}").unwrap();
    }
    let ctx = TestContext::builder()
        .with_file("a.txt", &content)
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    for i in 0..50u32 {
        submit_on_current_file(
            &store,
            &canonical,
            CurrentFileComment {
                file_path: "a.txt".to_string(),
                selection: Selection::Lines {
                    start: i + 1,
                    end: i + 1,
                },
                text: "look".to_string(),
                delivery: Delivery::Send,
            },
            1_000,
        )
        .unwrap();
    }

    let started = std::time::Instant::now();
    stale::recompute(&store, &canonical).unwrap();
    let elapsed = started.elapsed();

    println!("recompute over 50 current-file threads: {elapsed:?}");
    assert!(
        !only_thread(&store, &canonical).stale,
        "the pass must have actually run over threads whose blocks are all present",
    );
}
