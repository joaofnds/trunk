use super::*;

const STATES: [ThreadState; 4] = [
    ThreadState::Open,
    ThreadState::Addressed,
    ThreadState::Done,
    ThreadState::Dismissed,
];

/// All 16 (from, to) pairs × 2 channels: the 8 the spec's matrix legalizes,
/// and `illegal_transition` for the other 24 — identity transitions included.
#[test]
fn the_transition_matrix_is_exact() {
    use Channel::*;
    use ThreadState::*;

    let legal: &[(Channel, ThreadState, ThreadState)] = &[
        (Human, Open, Done),
        (Human, Open, Dismissed),
        (Human, Addressed, Done),
        (Human, Addressed, Dismissed),
        (Human, Addressed, Open),
        (Human, Done, Open),
        (Human, Dismissed, Open),
        (Agent, Open, Addressed),
    ];

    let mut checked = 0;
    for &channel in &[Human, Agent] {
        for &from in &STATES {
            for &to in &STATES {
                let result = from.transition(to, channel);
                let expect_legal = legal.contains(&(channel, from, to));
                assert_eq!(
                    result.is_ok(),
                    expect_legal,
                    "{channel:?} {from:?} -> {to:?}: expected legal={expect_legal}, got {result:?}",
                );
                match result {
                    Ok(state) => assert_eq!(state, to, "Ok must carry the state moved to"),
                    Err(err) => assert_eq!(err.code, Code::IllegalTransition),
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 32, "4 states x 4 states x 2 channels");
}

#[test]
fn a_second_addressed_claim_names_the_current_state() {
    let err = ThreadState::Addressed
        .transition(ThreadState::Addressed, Channel::Agent)
        .unwrap_err();

    assert_eq!(err.code, Code::IllegalTransition);
    assert!(
        err.message.contains("addressed"),
        "the error must name the CURRENT state, got {:?}",
        err.message,
    );
}

#[test]
fn a_stored_state_it_does_not_know_is_a_store_error() {
    let err = "bogus".parse::<ThreadState>().unwrap_err();

    assert_eq!(err.code, Code::Store);
}

/// `allowed_transitions` is `transition`'s legal set and nothing else, for
/// every state and channel — the two can never disagree.
#[test]
fn allowed_transitions_agree_with_the_matrix() {
    for &channel in &[Channel::Human, Channel::Agent] {
        for &from in &STATES {
            let allowed = from.allowed_transitions(channel);
            for &to in &STATES {
                assert_eq!(
                    allowed.contains(&to),
                    from.transition(to, channel).is_ok(),
                    "{channel:?} {from:?} -> {to:?}",
                );
            }
        }
    }
}

/// The order is the wire contract: the UI renders it verbatim, so
/// resolutions come before reopen.
#[test]
fn allowed_transitions_order_resolutions_before_reopen() {
    assert_eq!(
        ThreadState::Addressed.allowed_transitions(Channel::Human),
        vec![ThreadState::Done, ThreadState::Dismissed, ThreadState::Open],
    );
}
