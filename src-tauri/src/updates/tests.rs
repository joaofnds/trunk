use super::*;

#[test]
fn unaccepted_targets_cannot_start_signed_update_actions() {
    let mut coordinator = Coordinator::default();
    assert!(coordinator.begin_installable(Phase::Checking).is_err());
    assert!(!coordinator.status.eligible);
    assert_eq!(coordinator.resting_phase(), Phase::Manual);
}

#[test]
fn network_actions_are_serial_and_cancellation_keeps_ownership_until_settled() {
    let mut coordinator = Coordinator::default();
    coordinator.status.eligible = true;
    coordinator.status.adopted = true;
    coordinator.settle(None);
    let cancel = coordinator.begin_installable(Phase::Checking).unwrap();
    cancel.cancel();
    assert!(coordinator.begin_installable(Phase::Downloading).is_err());
    coordinator.settle(Some("cancelled".into()));
    assert_eq!(coordinator.status.phase, Phase::Idle);
    assert!(coordinator.begin_installable(Phase::Checking).is_ok());
}
