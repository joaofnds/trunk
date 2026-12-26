use trunk_review::test_review::Comment;
use trunk_review::thread_state::ThreadState;

use crate::cli::fixtures::binary::trunk_review;
use crate::cli::fixtures::reviewed::Reviewed;

#[test]
fn marks_an_open_thread_addressed() {
    let repo = Reviewed::new();

    let printed = repo.printed_by(&["address", repo.note.as_str()]);

    assert_eq!(printed, format!("{} claimed as addressed\n", repo.note));
    assert_eq!(repo.state_of(&repo.note), ThreadState::Addressed);
}

#[test]
fn keeps_the_commit_it_names_as_the_fix() {
    let repo = Reviewed::new();
    let head = repo.ctx.id_of("HEAD");

    repo.printed_by(&["address", repo.note.as_str(), "--commit", &head.short()]);

    assert_eq!(repo.commits_named_on(&repo.note), [Some(head)]);
}

#[test]
fn refuses_a_commit_the_repository_lacks_and_writes_nothing() {
    let repo = Reviewed::new();

    let refusal = repo.refusal_of(&["address", repo.note.as_str(), "--commit", "0badc0de"]);

    assert!(refusal.contains("no commit named 0badc0de"), "{refusal}");
    assert_eq!(repo.state_of(&repo.note), ThreadState::Open);
}

#[test]
fn refuses_a_thread_that_already_is_and_names_the_state_it_has() {
    let repo = Reviewed::new();
    repo.printed_by(&["address", repo.note.as_str()]);

    let refusal = repo.refusal_of(&["address", repo.note.as_str()]);

    assert!(refusal.contains("thread is addressed"), "{refusal}");
    assert_eq!(repo.commits_named_on(&repo.note), [None]);
}

#[test]
fn what_an_agent_does_to_one_review_leaves_the_document_of_another_as_it_was() {
    let repo = Reviewed::new();
    let elsewhere = repo.comment_in(&repo.unsent, Comment::saying("of another review"));
    let before = repo.printed_by(&["show", repo.sent.as_str()]);

    repo.printed_by(&["reply", elsewhere.as_str(), "an answer"]);
    repo.printed_by(&["address", elsewhere.as_str()]);

    assert_eq!(repo.printed_by(&["show", repo.sent.as_str()]), before);
}

mod no_command {
    use super::*;

    fn assert_unknown(verb: &str) {
        let scratch = tempfile::tempdir().unwrap();

        let answer = trunk_review(&[verb, "SOMEID"], scratch.path());

        assert_eq!(answer.status.code(), Some(2));
    }

    #[test]
    fn marks_a_thread_done() {
        assert_unknown("done");
    }

    #[test]
    fn dismisses_a_thread() {
        assert_unknown("dismiss");
    }

    #[test]
    fn reopens_a_thread() {
        assert_unknown("reopen");
    }
}
