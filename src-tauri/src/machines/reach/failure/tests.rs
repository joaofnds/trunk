use super::*;

#[test]
fn tailscale_slow_to_answer_here_does_not_say_the_other_machine_never_answered() {
    let failure = Failure::from(NoStatus::OutOfTime);

    assert_eq!(failure.reason, Unreached::Other);
}
