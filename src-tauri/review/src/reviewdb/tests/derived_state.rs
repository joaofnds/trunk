use crate::reviewdb::reviews::ReviewState;
use crate::reviewdb::tests::fixtures::sent_thread::a_sent_thread;
use crate::test_review::ReviewRepo;
use crate::thread_state::ThreadState;

#[test]
fn a_review_with_nothing_sent_is_settled() {
    let repo = ReviewRepo::empty();

    repo.hold("not sent yet");

    assert_eq!(repo.only_review().state, ReviewState::Settled);
}

#[test]
fn a_sent_open_thread_makes_the_review_open() {
    let (repo, _) = a_sent_thread(ThreadState::Open);

    assert_eq!(repo.only_review().state, ReviewState::Open);
}

#[test]
fn an_addressed_thread_keeps_the_review_open() {
    let (repo, _) = a_sent_thread(ThreadState::Addressed);

    assert_eq!(repo.only_review().state, ReviewState::Open);
}

#[test]
fn a_review_with_every_thread_resolved_is_settled() {
    let (repo, _) = a_sent_thread(ThreadState::Done);

    assert_eq!(repo.only_review().state, ReviewState::Settled);
}

#[test]
fn a_review_whose_every_unresolved_thread_is_stale_is_stale() {
    let (repo, first) = a_sent_thread(ThreadState::Open);
    let second = repo.comment("and this");

    repo.mark_stale(&first);
    repo.mark_stale(&second);

    assert_eq!(repo.only_review().state, ReviewState::Stale);
}

#[test]
fn one_fresh_unresolved_thread_keeps_a_partly_stale_review_open() {
    let (repo, first) = a_sent_thread(ThreadState::Open);
    repo.comment("still here");

    repo.mark_stale(&first);

    assert_eq!(repo.only_review().state, ReviewState::Open);
}

#[test]
fn a_stale_resolved_thread_leaves_the_review_settled() {
    let (repo, thread) = a_sent_thread(ThreadState::Done);

    repo.mark_stale(&thread);

    assert_eq!(repo.only_review().state, ReviewState::Settled);
}

#[test]
fn a_held_open_thread_leaves_a_settled_review_settled() {
    let (repo, _) = a_sent_thread(ThreadState::Done);

    repo.hold("not sent yet");

    assert_eq!(repo.only_review().state, ReviewState::Settled);
}

#[test]
fn a_held_fresh_thread_leaves_a_stale_review_stale() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);
    repo.mark_stale(&thread);

    repo.hold("not sent yet");

    assert_eq!(repo.only_review().state, ReviewState::Stale);
}

#[test]
fn reopening_a_thread_makes_a_settled_review_open() {
    let (repo, thread) = a_sent_thread(ThreadState::Done);

    repo.mark(&thread, ThreadState::Open, 1_002);

    assert_eq!(repo.only_review().state, ReviewState::Open);
}

#[test]
fn a_new_thread_in_a_settled_review_makes_it_open() {
    let (repo, _) = a_sent_thread(ThreadState::Done);

    repo.comment("one more thing");

    assert_eq!(repo.only_review().state, ReviewState::Open);
}

#[test]
fn sending_a_batch_of_resolved_threads_leaves_the_review_settled() {
    let repo = ReviewRepo::empty();
    let thread = repo.hold("x");
    repo.mark(&thread, ThreadState::Done, 1_001);

    repo.send(&repo.only_review().id, 1_002);

    assert_eq!(repo.only_review().state, ReviewState::Settled);
}
