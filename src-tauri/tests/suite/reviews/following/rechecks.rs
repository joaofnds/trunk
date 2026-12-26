use trunk_git::test_repo::git;
use trunk_review::reviewdb;

use crate::common::context::TestContext;
use crate::reviews::following::fixtures::clones::{
    behind_upstream, commented_then_pulled_with_rebase,
};
use crate::reviews::following::fixtures::comments::{comment_on, thread};

fn behind_the_stores_back(ctx: &TestContext, sql: &str) {
    rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE))
        .unwrap()
        .execute_batch(sql)
        .unwrap();
}

#[test]
fn a_thread_written_on_a_commit_that_already_left_the_graph_follows_on_the_next_recheck() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commented_then_pulled_with_rebase(&ctx, &store);
    let review = ctx.review();
    review.wait_for_background_work();
    let late = comment_on(&store, &ctx, written_on);

    review.refresh_staleness().unwrap();

    assert_eq!(
        thread(&store, &ctx, &late).anchor.unwrap().commit_oid,
        ctx.id_of("HEAD")
    );
}

#[test]
fn the_narrower_ref_recheck_announces_the_follow_it_makes() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commented_then_pulled_with_rebase(&ctx, &store);
    let review = ctx.review();
    review.wait_for_background_work();
    let late = comment_on(&store, &ctx, written_on);
    let announced = review.announcements();

    review.refresh_ref_staleness().unwrap();

    announced
        .try_recv()
        .expect("the ref recheck returned before announcing its follow");
    assert_eq!(
        thread(&store, &ctx, &late).anchor.unwrap().commit_oid,
        ctx.id_of("HEAD")
    );
}

#[test]
fn a_follow_decided_on_a_graph_older_than_the_published_one_moves_nothing() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let review = ctx.review();
    let before_the_pull = review.published_graph();
    commented_then_pulled_with_rebase(&ctx, &store);
    review.refresh_graph();
    review.wait_for_background_work();

    let moved = review.follow_against(&store, &before_the_pull);

    assert_eq!(moved, 0);
}

#[test]
fn a_follow_that_fails_still_lets_the_recheck_clear_a_stale_marker() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = ctx.id_of("HEAD");
    let id = comment_on(&store, &ctx, written_on);
    behind_the_stores_back(
        &ctx,
        &format!(
            "UPDATE threads SET stale = 1 WHERE id = '{id}';
             ALTER TABLE thread_follows RENAME TO thread_follows_gone;"
        ),
    );
    git(ctx.repo_path(), &["pull", "--rebase", "--quiet"]);
    let review = ctx.review();

    review.refresh_staleness().unwrap();

    behind_the_stores_back(
        &ctx,
        "ALTER TABLE thread_follows_gone RENAME TO thread_follows;",
    );
    let unmoved = thread(&store, &ctx, &id);
    assert_eq!(unmoved.anchor.unwrap().commit_oid, written_on);
    assert!(!unmoved.stale);
}

#[test]
fn a_commit_only_a_hidden_branch_reaches_keeps_its_threads_beside_its_cherry_pick() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree\n")
        .with_commit("base")
        .with_branch("side")
        .with_file("b.txt", "b\n")
        .with_commit("main moves on")
        .checkout("side")
        .with_file("a.txt", "one\ntwo\nthree\nfour\n")
        .with_commit("local adds four")
        .checkout("main")
        .build();
    let on_side = ctx.id_of("side");
    git(ctx.repo_path(), &["cherry-pick", "side"]);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let id = comment_on(&store, &ctx, on_side);
    let review = ctx.review();
    review.hide_ref("refs/heads/side");

    review.refresh_staleness().unwrap();

    assert_eq!(
        thread(&store, &ctx, &id).anchor.unwrap().commit_oid,
        on_side
    );
}
