use super::agent_actions;
use trunk_review::thread_state::ThreadState;

#[test]
fn an_open_thread_takes_a_reply_and_a_claim() {
    assert_eq!(agent_actions(ThreadState::Open), "reply, address");
}

#[test]
fn an_addressed_thread_takes_a_reply() {
    assert_eq!(agent_actions(ThreadState::Addressed), "reply");
}

#[test]
fn a_done_thread_takes_a_reply() {
    assert_eq!(agent_actions(ThreadState::Done), "reply");
}

#[test]
fn a_dismissed_thread_takes_a_reply() {
    assert_eq!(agent_actions(ThreadState::Dismissed), "reply");
}
