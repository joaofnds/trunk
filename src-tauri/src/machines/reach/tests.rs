mod failures;
mod tailscale_client;

use super::*;
use failures::{failed_dialing, failed_through, reached_through, where_nothing_listens};
use tailscale_client::signed_in;

#[test]
fn a_name_no_machine_can_have_is_refused_before_tailscale_is_asked() {
    let failure = reached_through(&serde_json::json!("not a status"), "a b");

    assert_eq!(failure, "it is no name a machine can have");
}

#[test]
fn a_machine_signed_in_with_another_login_is_not_dialed() {
    assert_eq!(
        reached_through(&signed_in(7, &[]), "eve-laptop"),
        "it is not signed in to Tailscale with this machine's login"
    );
}

#[test]
fn a_name_of_this_machine_is_not_dialed() {
    assert_eq!(
        reached_through(&signed_in(7, &[]), "here"),
        "it is this machine, whose repositories open here without the tailnet"
    );
}

#[test]
fn a_name_of_this_machine_in_another_case_is_not_dialed() {
    assert_eq!(
        reached_through(&signed_in(7, &[]), "Here"),
        "it is this machine, whose repositories open here without the tailnet"
    );
}

#[test]
fn a_name_the_tailnet_has_no_machine_by_is_not_dialed() {
    assert_eq!(
        reached_through(&signed_in(7, &[]), "nowhere"),
        "the tailnet has no machine by that name"
    );
}

#[test]
fn tailscale_still_starting_on_this_machine_may_be_reached_by_trying_again() {
    let mut starting = signed_in(7, &[]);
    starting["BackendState"] = serde_json::json!("Starting");

    let failure = failed_through(&starting, "delta");

    assert!(!failure.needs_a_change, "{failure:?}");
}

mod a_change_is_needed_before_dialing {
    use super::failures::assert_needs_a_change;
    use super::*;

    #[test]
    fn a_machine_signed_in_with_another_login() {
        assert_needs_a_change(&signed_in(7, &[]), "eve-laptop");
    }

    #[test]
    fn this_machine() {
        assert_needs_a_change(&signed_in(7, &[]), "here");
    }

    #[test]
    fn a_name_the_tailnet_does_not_hold() {
        assert_needs_a_change(&signed_in(7, &[]), "nowhere");
    }

    #[test]
    fn a_machine_dialed_from_a_tagged_one() {
        assert_needs_a_change(&signed_in(9, &["tag:ci"]), "delta");
    }
}

#[test]
fn tailscale_not_connected_on_this_machine_needs_a_change_first() {
    let mut stopped = signed_in(7, &[]);
    stopped["BackendState"] = serde_json::json!("Stopped");

    let failure = failed_through(&stopped, "delta");

    assert_eq!(failure.why, "Tailscale is not connected on this machine");
    assert!(failure.needs_a_change);
}

#[test]
fn a_machine_that_refuses_the_connection_needs_a_change_first() {
    let failure = failed_dialing(&where_nothing_listens());

    assert_eq!(failure.why, "Trunk is not sharing there");
    assert!(failure.needs_a_change);
    assert_eq!(failure.reason, Unreached::NotSharing);
}

#[test]
fn a_machine_that_cannot_be_connected_to_otherwise_may_answer_a_later_try() {
    let failure = failed_dialing("255.255.255.255:47801");

    assert_eq!(failure.why, "it could not be reached");
    assert!(!failure.needs_a_change);
}

#[test]
fn a_tagged_machine_dials_no_machine() {
    assert_eq!(
        reached_through(&signed_in(9, &["tag:ci"]), "delta"),
        "this machine is tagged in Tailscale, so no machine is its own"
    );
}
