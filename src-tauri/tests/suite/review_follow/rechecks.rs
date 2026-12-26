use trunk_git::test_repo::git;
use trunk_review::reviewdb;

use crate::common::context::TestContext;
use crate::common::review_writer::writing_elsewhere;
use crate::review_follow::fixtures::clones::{
    behind_upstream, commented_then_pulled_with_rebase, commit_at,
};
use crate::review_follow::fixtures::comments::{comment_on, thread};
use crate::review_follow::fixtures::rechecks::follow;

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
    let late = comment_on(&store, &ctx, written_on, 4);

    review.refresh_staleness().unwrap();

    assert_eq!(
        thread(&store, &ctx, &late).anchor.unwrap().commit_oid,
        commit_at(&ctx, "HEAD")
    );
}

#[test]
fn the_narrower_ref_recheck_announces_the_follow_it_makes() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commented_then_pulled_with_rebase(&ctx, &store);
    let review = ctx.review();
    review.wait_for_background_work();
    let late = comment_on(&store, &ctx, written_on, 4);
    let announced = review.announcements();

    review.refresh_ref_staleness().unwrap();

    announced
        .try_recv()
        .expect("the ref recheck returned before announcing its follow");
    assert_eq!(
        thread(&store, &ctx, &late).anchor.unwrap().commit_oid,
        commit_at(&ctx, "HEAD")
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
fn a_follow_with_nothing_to_move_waits_for_no_other_writer() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    comment_on(&store, &ctx, commit_at(&ctx, "HEAD"), 4);
    let _writer = writing_elsewhere(&ctx);

    let moved = follow(&store, &ctx);

    assert_eq!(moved, 0);
}

#[test]
fn a_follow_that_fails_still_lets_the_recheck_clear_a_stale_marker() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_on(&store, &ctx, written_on, 4);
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
