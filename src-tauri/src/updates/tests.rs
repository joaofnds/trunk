use super::*;

#[test]
fn a_copy_that_cannot_install_updates_starts_no_signed_action() {
    let mut coordinator = Coordinator::default();
    assert!(coordinator.begin_installable(Phase::Checking).is_err());
    assert!(!coordinator.status.eligible);
    assert_eq!(coordinator.resting_phase(), Phase::Manual);
}

#[test]
fn network_actions_are_serial_and_cancellation_keeps_ownership_until_settled() {
    let mut coordinator = Coordinator {
        target: Some(Target::MacAppleSilicon),
        ..Coordinator::default()
    };
    coordinator.settle(None);
    let (cancel, _) = coordinator.begin_installable(Phase::Checking).unwrap();
    cancel.cancel();
    assert!(coordinator.begin_installable(Phase::Downloading).is_err());
    coordinator.settle(Some("cancelled".into()));
    assert_eq!(coordinator.status.phase, Phase::Idle);
    assert!(coordinator.begin_installable(Phase::Checking).is_ok());
}
