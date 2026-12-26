use crate::reviewdb::ids::{ReplyId, ThreadId};
use crate::reviewdb::replies;
use crate::reviewdb::tests::fixtures::sent_thread::a_sent_thread;
use crate::test_review::ReviewRepo;
use crate::thread_state::ThreadState;

fn delete_reply(repo: &ReviewRepo, reply: &ReplyId) {
    repo.store
        .write(|tx| replies::delete(tx, &repo.canonical, reply))
        .unwrap();
}

#[test]
fn a_deleted_thread_leaves_its_review() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);

    repo.delete_thread(&thread);

    assert!(repo.threads_of(&repo.only_review().id).is_empty());
}

#[test]
fn a_deleted_sent_reply_leaves_its_thread() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);
    let reply = repo.reply(&thread);

    delete_reply(&repo, &reply);

    assert!(repo.replies(&thread).is_empty());
}

#[test]
fn a_deleted_held_reply_leaves_its_thread() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);
    let reply = repo.hold_reply(&thread);

    delete_reply(&repo, &reply);

    assert!(repo.replies(&thread).is_empty());
}

#[test]
fn deleting_an_unknown_reply_leaves_the_others() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);
    repo.reply(&thread);

    delete_reply(&repo, &ReplyId::from("MISSING1"));

    assert_eq!(repo.replies(&thread).len(), 1);
}

#[test]
fn deleting_an_unknown_thread_leaves_the_others() {
    let repo = ReviewRepo::empty();
    repo.comment("survivor");

    repo.delete_thread(&ThreadId::from("no-such-id"));

    assert_eq!(repo.threads().len(), 1);
}
