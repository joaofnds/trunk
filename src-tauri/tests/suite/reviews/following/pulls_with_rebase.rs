use trunk_git::test_repo::{DEADLINE, git};
use trunk_review::reviewdb;

use crate::reviews::following::fixtures::clones::behind_upstream;
use crate::reviews::following::fixtures::comments::{comment_on, thread};

#[test]
fn opening_the_repository_after_a_pull_with_rebase_in_a_terminal_moves_its_threads() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = ctx.id_of("HEAD");
    let id = comment_on(&store, &ctx, written_on);
    git(ctx.repo_path(), &["pull", "--rebase", "--quiet"]);
    let replayed = ctx.id_of("HEAD");
    let review = ctx.review_before_opening();
    let announced = review.announcements();

    review.open();

    announced
        .recv_timeout(DEADLINE)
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
    let written_on = ctx.id_of("HEAD");
    let id = comment_on(&store, &ctx, written_on);
    git(ctx.repo_path(), &["pull", "--rebase", "--quiet"]);
    let replayed = ctx.id_of("HEAD");
    let announced = review.announcements();

    review.refresh_graph();

    announced
        .recv_timeout(DEADLINE)
        .expect("the app never announced a follow");
    assert_eq!(
        thread(&store, &ctx, &id).anchor.unwrap().commit_oid,
        replayed
    );
}
