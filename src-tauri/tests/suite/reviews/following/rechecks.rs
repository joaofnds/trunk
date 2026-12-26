use trunk_git::test_repo::git;
use trunk_review::reviewdb;
use trunk_review::test_review::mark_stale;

use crate::common::context::TestContext;
use crate::reviews::fixtures::stored::Stored;

#[test]
fn a_thread_written_on_a_commit_that_already_left_the_graph_follows_on_the_next_recheck() {
    let repo = Stored::behind_upstream();
    let written_on = repo.pull_with_rebase_after_a_comment();
    let review = repo.ctx.review();
    review.wait_for_background_work();
    let late = repo.comment_on_the_fourth_line(written_on);

    review.refresh_staleness().unwrap();

    assert_eq!(repo.commit_of(&late), repo.ctx.id_of("HEAD"));
}

#[test]
fn the_narrower_ref_recheck_announces_the_follow_it_makes() {
    let repo = Stored::behind_upstream();
    let written_on = repo.pull_with_rebase_after_a_comment();
    let review = repo.ctx.review();
    review.wait_for_background_work();
    let late = repo.comment_on_the_fourth_line(written_on);
    let announced = review.announcements();

    review.refresh_ref_staleness().unwrap();

    announced
        .try_recv()
        .expect("the ref recheck returned before announcing its follow");
    assert_eq!(repo.commit_of(&late), repo.ctx.id_of("HEAD"));
}

#[test]
fn a_follow_decided_on_a_graph_older_than_the_published_one_moves_nothing() {
    let repo = Stored::behind_upstream();
    let review = repo.ctx.review();
    let before_the_pull = review.published_graph();
    repo.pull_with_rebase_after_a_comment();
    review.refresh_graph();
    review.wait_for_background_work();

    let moved = review.follow_against(&repo, &before_the_pull);

    assert_eq!(moved, 0);
}

mod when_a_follow_fails {
    use super::*;

    fn behind_the_stores_back(repo: &Stored, sql: &str) {
        rusqlite::Connection::open(repo.ctx.data_dir().join(reviewdb::DB_FILE))
            .unwrap()
            .execute_batch(sql)
            .unwrap();
    }

    #[test]
    fn the_recheck_still_clears_a_stale_marker() {
        let repo = Stored::behind_upstream();
        let written_on = repo.ctx.id_of("HEAD");
        let thread = repo.comment_on_the_fourth_line(written_on);
        mark_stale(&repo.store, &thread);
        behind_the_stores_back(
            &repo,
            "ALTER TABLE thread_follows RENAME TO thread_follows_gone;",
        );
        repo.pull_with_rebase();

        repo.ctx.review().refresh_staleness().unwrap();

        behind_the_stores_back(
            &repo,
            "ALTER TABLE thread_follows_gone RENAME TO thread_follows;",
        );
        assert_eq!(repo.commit_of(&thread), written_on);
        assert!(!repo.is_stale(&thread));
    }
}

#[test]
fn a_commit_only_a_hidden_branch_reaches_keeps_its_threads_beside_its_cherry_pick() {
    let repo = Stored::over(
        TestContext::builder()
            .with_file("a.txt", "one\ntwo\nthree\n")
            .with_commit("base")
            .with_branch("side")
            .with_file("b.txt", "b\n")
            .with_commit("main moves on")
            .checkout("side")
            .with_file("a.txt", "one\ntwo\nthree\nfour\n")
            .with_commit("local adds four")
            .checkout("main")
            .build(),
    );
    let on_side = repo.ctx.id_of("side");
    git(repo.ctx.repo_path(), &["cherry-pick", "side"]);
    let thread = repo.comment_on_the_fourth_line(on_side);
    let review = repo.ctx.review();
    review.hide_ref("refs/heads/side");

    review.refresh_staleness().unwrap();

    assert_eq!(repo.commit_of(&thread), on_side);
}
