mod texts;

use trunk_git::error::Code;

use crate::reviewdb::ids::ThreadId;
use crate::reviewdb::statements::Statements;
use crate::reviewdb::tests::fixtures::sent_thread::a_sent_thread;
use crate::reviewdb::{replies, threads};
use crate::test_review::ReviewRepo;
use crate::thread_state::ThreadState;
use texts::texts;

#[test]
fn an_edited_comment_keeps_its_state() {
    let (repo, thread) = a_sent_thread(ThreadState::Addressed);

    repo.edit_comment(&thread, "edited", 1_002);

    assert_eq!(repo.only_thread().state, ThreadState::Addressed);
}

#[test]
fn only_the_named_thread_takes_the_edit() {
    let repo = ReviewRepo::empty();
    let first = repo.comment("first");
    repo.comment("second");

    repo.edit_comment(&first, "first (edited)", 3_000);

    assert_eq!(texts(&repo), ["first (edited)", "second"]);
}

#[test]
fn a_sent_reply_takes_an_edit() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);
    let reply = repo.reply(&thread);

    repo.store
        .write(|transaction| {
            replies::edit(transaction, &repo.canonical, &reply, "edited reply", 1_002)
        })
        .unwrap();

    assert_eq!(repo.replies(&thread)[0].text, "edited reply");
}

#[test]
fn an_agent_reply_refuses_an_edit() {
    let repo = ReviewRepo::empty();
    let thread = repo.comment("x");
    let reply = repo.agent_reply(&thread);

    let refused = repo
        .refusal_of(|transaction, repo| replies::edit(transaction, repo, &reply, "hacked", 1_002));

    assert_eq!(refused, Code::NotEditable);
}

#[test]
fn an_agent_thread_refuses_an_edit() {
    let repo = ReviewRepo::empty();
    let thread = repo.comment("x");
    repo.store
        .write(|transaction| transaction.run("UPDATE threads SET channel = 'agent'", []))
        .unwrap();

    let refused = repo
        .refusal_of(|transaction, repo| threads::edit(transaction, repo, &thread, "hacked", 1_002));

    assert_eq!(refused, Code::NotEditable);
}

#[test]
fn an_unknown_thread_is_not_found_and_leaves_the_others_as_they_were() {
    let repo = ReviewRepo::empty();
    repo.comment("untouched");
    let unknown = ThreadId::from("no-such-id");

    let refused = repo.refusal_of(|transaction, repo| {
        threads::edit(transaction, repo, &unknown, "ignored", 2_000)
    });

    assert_eq!(refused, Code::NotFound);
    assert_eq!(texts(&repo), ["untouched"]);
}
