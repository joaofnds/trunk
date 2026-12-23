use std::time::Duration;
use trunk_review::reviewdb;

use crate::review_follow::fixtures::clones::{behind_upstream, git};
use crate::review_follow::fixtures::comments::{comment_on, thread};
use crate::review_follow::fixtures::rechecks::follow;

/// How long a test waits for the app to announce a follow before calling it
/// absent. It bounds a failure, never a pass.
const ANNOUNCE_TIMEOUT: Duration = Duration::from_secs(30);

#[test]
fn a_thread_follows_its_commit_through_a_pull_with_rebase() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = git(&ctx, &["rev-parse", "HEAD"]);
    let id = comment_on(&store, &ctx, &written_on, 4);
    git(&ctx, &["pull", "--rebase", "--quiet"]);
    let replayed = git(&ctx, &["rev-parse", "HEAD"]);

    let moved = follow(&store, &ctx);

    let followed = thread(&store, &ctx, &id);
    let anchor = followed.anchor.unwrap();
    assert_eq!(moved, 1);
    assert_eq!(anchor.commit_oid, replayed);
    assert_eq!((anchor.start_line, anchor.end_line), (5, 5));
    assert!(!followed.stale);
}

#[test]
fn opening_the_repository_after_a_pull_with_rebase_in_a_terminal_moves_its_threads() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = git(&ctx, &["rev-parse", "HEAD"]);
    let id = comment_on(&store, &ctx, &written_on, 4);
    git(&ctx, &["pull", "--rebase", "--quiet"]);
    let replayed = git(&ctx, &["rev-parse", "HEAD"]);
    let review = ctx.review();
    review.unregister();
    let announced = review.reviews_changed_events();

    review.publish_graph();

    announced
        .recv_timeout(ANNOUNCE_TIMEOUT)
        .expect("the app never announced a follow");
    assert_eq!(
        thread(&store, &ctx, &id).anchor.unwrap().commit_oid,
        replayed
    );
}

#[test]
fn a_pull_with_rebase_in_a_terminal_moves_the_threads_of_an_open_repository_on_its_next_graph() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let review = ctx.review();
    review.publish_graph();
    let written_on = git(&ctx, &["rev-parse", "HEAD"]);
    let id = comment_on(&store, &ctx, &written_on, 4);
    git(&ctx, &["pull", "--rebase", "--quiet"]);
    let replayed = git(&ctx, &["rev-parse", "HEAD"]);
    let announced = review.reviews_changed_events();

    review.publish_graph();

    announced
        .recv_timeout(ANNOUNCE_TIMEOUT)
        .expect("the app never announced a follow");
    assert_eq!(
        thread(&store, &ctx, &id).anchor.unwrap().commit_oid,
        replayed
    );
}
