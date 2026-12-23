use trunk_review::reviewdb;

use crate::common::context::TestContext;
use crate::review_follow::fixtures::clones::{BASE, LOCAL, behind_upstream, git, same_second_pair};
use crate::review_follow::fixtures::comments::{comment_on, thread};
use crate::review_follow::fixtures::rechecks::follow;

#[test]
fn a_dropped_commit_never_hands_its_threads_to_a_sibling_from_the_same_second() {
    let ctx = same_second_pair();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = git(&ctx, &["rev-parse", "HEAD"]);
    let id = comment_on(&store, &ctx, &written_on, 4);
    git(&ctx, &["reset", "--quiet", "--keep", "HEAD~1"]);

    let moved = follow(&store, &ctx);

    assert_eq!(moved, 0);
    assert_eq!(
        thread(&store, &ctx, &id).anchor.unwrap().commit_oid,
        written_on
    );
}

#[test]
fn a_thread_on_a_review_snapshot_never_follows_a_look_alike_commit() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let snapshot = git(&ctx, &["rev-parse", "HEAD"]);
    store
        .write(|tx| reviewdb::minted::record(tx, &canonical, &snapshot))
        .unwrap();
    let id = comment_on(&store, &ctx, &snapshot, 4);
    git(&ctx, &["pull", "--rebase", "--quiet"]);

    let moved = follow(&store, &ctx);

    assert_eq!(moved, 0);
    assert_eq!(
        thread(&store, &ctx, &id).anchor.unwrap().commit_oid,
        snapshot
    );
}

#[test]
fn a_commit_only_a_hidden_branch_reaches_keeps_its_threads_beside_its_cherry_pick() {
    let ctx = TestContext::builder()
        .with_file("a.txt", BASE)
        .with_commit("base")
        .build();
    git(&ctx, &["checkout", "--quiet", "-b", "side"]);
    std::fs::write(ctx.repo_path().join("a.txt"), LOCAL).unwrap();
    git(
        &ctx,
        &["commit", "--quiet", "--all", "--message", "local adds four"],
    );
    let on_side = git(&ctx, &["rev-parse", "HEAD"]);
    git(&ctx, &["checkout", "--quiet", "main"]);
    std::fs::write(ctx.repo_path().join("b.txt"), "b\n").unwrap();
    git(&ctx, &["add", "b.txt"]);
    git(&ctx, &["commit", "--quiet", "--message", "main moves on"]);
    git(&ctx, &["cherry-pick", "side"]);
    assert_ne!(git(&ctx, &["rev-parse", "HEAD"]), on_side);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let id = comment_on(&store, &ctx, &on_side, 4);
    let review = ctx.review();
    review.hide_ref("refs/heads/side");
    review.publish_graph();

    review.refresh_staleness().unwrap();

    assert_eq!(
        thread(&store, &ctx, &id).anchor.unwrap().commit_oid,
        on_side
    );
}

#[test]
fn a_commit_with_two_look_alike_copies_keeps_its_threads() {
    let ctx = TestContext::builder()
        .with_file("a.txt", BASE)
        .with_commit("base")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), LOCAL).unwrap();
    git(
        &ctx,
        &["commit", "--quiet", "--all", "--message", "local adds four"],
    );
    let written_on = git(&ctx, &["rev-parse", "HEAD"]);
    for (branch, file) in [("one", "b.txt"), ("two", "c.txt")] {
        git(&ctx, &["checkout", "--quiet", "-b", branch, "HEAD~1"]);
        std::fs::write(ctx.repo_path().join(file), "x\n").unwrap();
        git(&ctx, &["add", file]);
        git(&ctx, &["commit", "--quiet", "--message", branch]);
        git(&ctx, &["cherry-pick", &written_on]);
        git(&ctx, &["checkout", "--quiet", "main"]);
    }
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let id = comment_on(&store, &ctx, &written_on, 4);
    git(&ctx, &["reset", "--quiet", "--keep", "HEAD~1"]);

    let moved = follow(&store, &ctx);

    assert_eq!(moved, 0);
    assert_eq!(
        thread(&store, &ctx, &id).anchor.unwrap().commit_oid,
        written_on
    );
}
