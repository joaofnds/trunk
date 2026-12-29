use trunk_git::test_repo::DEADLINE;

use crate::reviews::fixtures::stored::Stored;

#[test]
fn opening_the_repository_after_a_pull_with_rebase_in_a_terminal_moves_its_threads() {
    let repo = Stored::behind_upstream();
    let thread = repo.comment_on_the_fourth_line(repo.context.id_of("HEAD"));
    repo.pull_with_rebase();
    let review = repo.context.review_before_opening();
    let announced = review.announcements();

    review.open();

    announced
        .recv_timeout(DEADLINE)
        .expect("the app never announced a follow");
    assert_eq!(repo.commit_of(&thread), repo.context.id_of("HEAD"));
}

#[test]
fn a_pull_with_rebase_in_a_terminal_moves_the_threads_of_an_open_repository_on_its_next_graph() {
    let repo = Stored::behind_upstream();
    let review = repo.context.review();
    let thread = repo.comment_on_the_fourth_line(repo.context.id_of("HEAD"));
    repo.pull_with_rebase();
    let announced = review.announcements();

    review.refresh_graph();

    announced
        .recv_timeout(DEADLINE)
        .expect("the app never announced a follow");
    assert_eq!(repo.commit_of(&thread), repo.context.id_of("HEAD"));
}
