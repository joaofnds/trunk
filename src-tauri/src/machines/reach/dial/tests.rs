use super::*;
use crate::machines::reach::{needs_a_change, unreached};

fn answered(status: u16) -> String {
    let response = tungstenite::http::Response::builder()
        .status(status)
        .body(None)
        .unwrap();

    refused(&tungstenite::Error::Http(Box::new(response))).to_string()
}

#[test]
fn a_machine_that_lets_only_its_owner_in_says_so() {
    assert_eq!(
        answered(403),
        "it lets in only devices signed in to Tailscale with its own login"
    );
}

#[test]
fn a_machine_whose_tailscale_cannot_say_who_may_come_in_says_so() {
    assert_eq!(
        answered(503),
        "Tailscale there did not say who may come in, or Trunk there is stopping"
    );
}

#[test]
fn a_machine_serving_as_many_windows_as_it_can_says_so() {
    assert_eq!(
        answered(429),
        "Trunk there serves as many windows as it can at once, so close one of them"
    );
}

#[test]
fn a_machine_with_nothing_behind_its_serve_mapping_has_its_background_service_stopped() {
    assert_eq!(answered(502), "Trunk's background service there stopped");
}

#[test]
fn a_machine_that_answers_as_trunk_does_not_names_its_answer() {
    assert_eq!(answered(404), "it answered 404 where Trunk was expected");
}

#[test]
fn a_machine_whose_connection_fails_before_it_answers_could_not_be_reached() {
    let failure = refused(&tungstenite::Error::ConnectionClosed).to_string();

    assert_eq!(failure, "it could not be reached");
}

#[test]
fn a_machine_that_could_not_be_reached_may_be_reached_by_trying_again() {
    let failure = refused(&tungstenite::Error::ConnectionClosed);

    assert!(!needs_a_change(&failure));
}

macro_rules! answered_needing_a_change {
    ($($name:ident: $status:expr => $needs:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let response = tungstenite::http::Response::builder()
                    .status($status)
                    .body(None)
                    .unwrap();

                let failure = refused(&tungstenite::Error::Http(Box::new(response)));

                assert_eq!(needs_a_change(&failure), $needs);
            }
        )*
    };
}

answered_needing_a_change! {
    a_machine_that_lets_only_its_owner_in_needs_a_change_first: 403 => true;
    a_machine_serving_as_many_windows_as_it_can_needs_a_change_first: 429 => true;
    a_machine_with_nothing_behind_its_serve_mapping_needs_a_change_first: 502 => true;
    a_machine_whose_trunk_may_be_stopping_may_be_reached_by_trying_again: 503 => false;
    a_machine_that_answers_as_trunk_does_not_may_be_reached_by_trying_again: 404 => false;
}

macro_rules! answered_as {
    ($($name:ident: $status:expr => $reason:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let response = tungstenite::http::Response::builder()
                    .status($status)
                    .body(None)
                    .unwrap();

                let failure = refused(&tungstenite::Error::Http(Box::new(response)));

                assert_eq!(unreached(&failure), $reason);
            }
        )*
    };
}

answered_as! {
    a_machine_serving_as_many_windows_as_it_can_is_full: 429 => Unreached::Full;
    a_machine_with_nothing_behind_its_serve_mapping_is_not_serving: 502 => Unreached::NotServing;
    a_machine_that_cannot_take_a_connection_now_is_busy: 503 => Unreached::Busy;
    a_machine_whose_listener_has_no_secret_has_broken_sharing: 404 => Unreached::BrokenSharing;
    a_machine_that_lets_only_its_owner_in_is_unreached_otherwise: 403 => Unreached::Other;
    a_machine_answering_as_nothing_trunk_says_is_unreached_otherwise: 418 => Unreached::Other;
}

#[test]
fn a_machine_whose_connection_fails_before_it_answers_is_unreached_otherwise() {
    let failure = refused(&tungstenite::Error::ConnectionClosed);

    assert_eq!(unreached(&failure), Unreached::Other);
}

#[test]
fn a_try_given_up_before_the_machine_answered_had_no_answer() {
    let failure = io::Error::new(io::ErrorKind::TimedOut, "it did not answer in time");

    assert_eq!(unreached(&failure), Unreached::NoAnswer);
}
