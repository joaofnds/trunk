use trunk_git::error::Code;

use crate::channel::Channel;
use crate::reviewdb::statements::Statements;
use crate::reviewdb::tests::fixtures::sent_thread::a_sent_thread;
use crate::reviewdb::threads;
use crate::test_review::ReviewRepo;
use crate::thread_state::ThreadState;

#[test]
fn a_human_cannot_claim_a_thread_was_addressed() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);

    let refused = repo.refusal_of(|tx, repo| {
        let (state, from) = (ThreadState::Addressed, Channel::Human);
        threads::set_state(tx, repo, &thread, state, from, 1_001)
    });

    assert_eq!(refused, Code::IllegalTransition);
}

mod in_the_schema {
    use super::*;

    fn refusal_of(column: &str, value: &str) -> Code {
        let repo = ReviewRepo::empty();
        repo.comment("x");

        repo.refusal_of(|tx, _| tx.run(&format!("UPDATE threads SET {column} = ?1"), [value]))
    }

    #[test]
    fn a_state_outside_the_set_is_refused() {
        assert_eq!(refusal_of("state", "sideways"), Code::Store);
    }

    #[test]
    fn a_channel_outside_the_set_is_refused() {
        assert_eq!(refusal_of("channel", "robot"), Code::Store);
    }

    #[test]
    fn a_side_outside_the_set_is_refused() {
        assert_eq!(refusal_of("side", "Sideways"), Code::Store);
    }
}
