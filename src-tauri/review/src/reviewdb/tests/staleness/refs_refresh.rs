use crate::reviewdb::stale;
use crate::submission::submit;
use crate::{resolution, reviewdb};

use crate::reviewdb::tests::fixtures::anchored_threads::{
    a_diff_thread_on, a_repo_with_a_pinned_block, a_thread_on_a_workdir_snapshot,
};
use crate::reviewdb::tests::fixtures::objects;
use crate::reviewdb::tests::fixtures::stored::only_thread;
use crate::test_context::TestContext;

#[test]
fn refs_refresh_preserves_current_file_staleness_and_resolution() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "pinned\n", "pinned", 1);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "changed\n").unwrap();

    assert_eq!(stale::recompute_refs(&store, &canonical).unwrap(), 0);
    assert!(!only_thread(&store, &canonical).stale);
    assert_eq!(
        resolution::of_commit_threads(&store, &canonical, None).unwrap(),
        [] as [crate::resolution::CommentResolution; 0]
    );
    assert_eq!(stale::recompute(&store, &canonical).unwrap(), 1);
}

#[test]
fn refs_refresh_preserves_snapshot_supersession() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("snapshot comment");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "changed\n").unwrap();

    assert_eq!(stale::recompute_refs(&store, &canonical).unwrap(), 0);
    assert!(!only_thread(&store, &canonical).stale);
    assert_eq!(stale::recompute(&store, &canonical).unwrap(), 1);
    assert_eq!(stale::recompute_refs(&store, &canonical).unwrap(), 0);
    assert!(only_thread(&store, &canonical).stale);
}

#[test]
fn refs_refresh_recovers_a_snapshot_anchor_without_clearing_supersession() {
    let (ctx, store, snapshot) = a_thread_on_a_workdir_snapshot("snapshot comment");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "changed\n").unwrap();
    stale::recompute(&store, &canonical).unwrap();
    let object = objects::loose_object(&ctx, snapshot);
    let bytes = std::fs::read(&object).unwrap();
    std::fs::remove_file(&object).unwrap();

    let missing = resolution::of_commit_threads(&store, &canonical, None).unwrap();

    assert_eq!(missing.len(), 1);
    assert_eq!(
        missing[0].reason,
        Some(crate::resolution::OrphanReason::CommitGone)
    );
    assert!(only_thread(&store, &canonical).stale);

    std::fs::write(&object, bytes).unwrap();
    assert_eq!(stale::recompute_refs(&store, &canonical).unwrap(), 0);
    let restored = resolution::of_commit_threads(&store, &canonical, None).unwrap();

    assert_eq!(restored.len(), 1);
    assert!(restored[0].resolvable);
    assert_eq!(restored[0].reason, None);
    assert!(only_thread(&store, &canonical).stale);
}

#[test]
fn refs_refresh_recovers_a_restored_commit_anchor() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let oid = objects::a_commit_off_every_branch(&ctx);
    submit(&store, &canonical, a_diff_thread_on(oid), 1_000).unwrap();
    let object = objects::loose_object(&ctx, oid);
    let bytes = std::fs::read(&object).unwrap();
    std::fs::remove_file(&object).unwrap();
    assert_eq!(stale::recompute_refs(&store, &canonical).unwrap(), 1);
    assert!(only_thread(&store, &canonical).stale);
    assert!(!resolution::of_commit_threads(&store, &canonical, None).unwrap()[0].resolvable);
    std::fs::write(&object, bytes).unwrap();

    assert_eq!(stale::recompute_refs(&store, &canonical).unwrap(), 1);
    assert!(!only_thread(&store, &canonical).stale);
    assert!(resolution::of_commit_threads(&store, &canonical, None).unwrap()[0].resolvable);
}
