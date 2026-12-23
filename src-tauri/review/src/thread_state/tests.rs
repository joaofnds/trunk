use super::*;

/// The states a thread that is `from` may move to when `by` asks, in the order the user
/// is offered them.
fn offered(from: ThreadState, by: Channel) -> Vec<ThreadState> {
    from.allowed_transitions(by)
}

mod the_user {
    use super::ThreadState::{Addressed, Dismissed, Done, Open};
    use super::*;

    #[test]
    fn settles_an_open_thread() {
        assert_eq!(offered(Open, Channel::Human), [Done, Dismissed]);
    }

    #[test]
    fn settles_an_addressed_thread_or_rejects_the_claim() {
        assert_eq!(offered(Addressed, Channel::Human), [Done, Dismissed, Open]);
    }

    #[test]
    fn reopens_a_done_thread() {
        assert_eq!(offered(Done, Channel::Human), [Open]);
    }

    #[test]
    fn reopens_a_dismissed_thread() {
        assert_eq!(offered(Dismissed, Channel::Human), [Open]);
    }
}

mod the_agent {
    use super::ThreadState::{Addressed, Dismissed, Done, Open};
    use super::*;

    #[test]
    fn claims_an_open_thread() {
        assert_eq!(offered(Open, Channel::Agent), [Addressed]);
    }

    #[test]
    fn moves_an_addressed_thread_nowhere() {
        assert_eq!(offered(Addressed, Channel::Agent), []);
    }

    #[test]
    fn moves_a_done_thread_nowhere() {
        assert_eq!(offered(Done, Channel::Agent), []);
    }

    #[test]
    fn moves_a_dismissed_thread_nowhere() {
        assert_eq!(offered(Dismissed, Channel::Agent), []);
    }
}

#[test]
fn a_legal_move_gives_the_state_moved_to() {
    let moved = ThreadState::Open.transition(ThreadState::Addressed, Channel::Agent);

    assert_eq!(moved.unwrap(), ThreadState::Addressed);
}

/// The CLI prints the message, which is how an agent learns the thread was claimed already.
#[test]
fn a_second_claim_is_refused_naming_the_state_it_found() {
    let refused = ThreadState::Addressed
        .transition(ThreadState::Addressed, Channel::Agent)
        .unwrap_err();

    assert_eq!(
        (refused.code, refused.message.as_str()),
        (Code::IllegalTransition, "thread is addressed")
    );
}
