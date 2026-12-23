use super::agent_actions;
use trunk_review::channel::Channel;
use trunk_review::thread_state::ThreadState;

#[test]
fn the_actions_line_follows_the_transition_matrix() {
    // The plain line and --json's allowed_transitions answer the same
    // question, so they must not be able to disagree.
    for state in [
        ThreadState::Open,
        ThreadState::Addressed,
        ThreadState::Done,
        ThreadState::Dismissed,
    ] {
        let claims = state.allowed_transitions(Channel::Agent).len();
        let line = agent_actions(state);

        assert_eq!(
            line.split(", ").count(),
            claims + 1,
            "{state:?} allows {claims} claims plus the reply, got {line:?}",
        );
    }
    assert_eq!(agent_actions(ThreadState::Open), "reply, address");
    assert_eq!(agent_actions(ThreadState::Done), "reply");
}
