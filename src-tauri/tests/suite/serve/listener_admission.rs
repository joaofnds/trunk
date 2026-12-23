use serde_json::json;

use crate::common::serve::listener::Deadlines;
use crate::common::serve::web_socket::through_serve;
use crate::serve::fixtures::answers::strings;
use crate::serve::fixtures::server::OWNER;
use crate::serve::fixtures::server::harness;
use crate::serve::fixtures::server::repository;

#[test]
fn a_listener_serves_a_session_to_an_upgrade_from_its_own_login() {
    let repository = repository();
    let listening = harness().listen();

    let mut viewer = listening.upgrade(OWNER).unwrap();
    viewer.call("open_repo", json!({ "path": repository.path() }));
    let graph = viewer.call(
        "get_commit_graph",
        json!({ "path": repository.path(), "offset": 0 }),
    );

    assert_eq!(viewer.hello()["trunk"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        strings(&graph["commits"], "summary"),
        ["second commit", "first commit"]
    );
}

#[test]
fn a_listener_refuses_an_upgrade_that_did_not_come_through_serve_before_it_asks_tailscale() {
    let mut listening = harness().listen();

    let refused = listening.upgrade_not_through_serve(OWNER);

    assert_eq!(refused.err(), Some(404));
    assert_eq!(listening.said(), Vec::<String>::new());
    assert_eq!(listening.tailscale.times_asked(), 0);
}

#[test]
fn a_listener_that_finds_no_secret_lets_nobody_in() {
    let mut listening = harness().with_no_secret().listen();

    let refused = listening.upgrade(OWNER);

    assert_eq!(refused.err(), Some(404));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_refuses_an_upgrade_from_another_login_and_starts_nothing() {
    let mut listening = harness().listen();

    let refused = listening.upgrade(Some("eve@example.com"));

    assert_eq!(refused.err(), Some(403));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_refuses_an_upgrade_with_no_login_as_from_a_tagged_device() {
    let mut listening = harness().listen();

    let refused = listening.upgrade(None);

    assert_eq!(refused.err(), Some(403));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_refuses_an_upgrade_a_web_page_made_from_its_own_logins_device_and_starts_nothing() {
    let mut listening = harness().listen();

    let refused = listening.upgrade_from_a_web_page(OWNER, "https://evil.example");

    assert_eq!(refused.err(), Some(403));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_refuses_a_plain_request_and_a_preflight_from_its_own_login() {
    let mut listening = harness().listen();
    let from_the_owner =
        "Host: delta.tail1234.ts.net:47801\r\nTailscale-User-Login: ada@example.com\r\n";

    let root = through_serve("/");

    let plain = listening.request(&format!("GET {root} HTTP/1.1\r\n{from_the_owner}\r\n"));
    let preflight = listening.request(&format!(
        "OPTIONS {root} HTTP/1.1\r\n{from_the_owner}Origin: https://example.com\r\nAccess-Control-Request-Method: GET\r\n\r\n"
    ));

    assert_eq!((plain, preflight), (400, 400));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_whose_tailscale_fails_refuses_an_upgrade_as_unable_to_say_who_may_come_in() {
    let mut listening = harness().listen();
    listening.tailscale.fail();

    let refused = listening.upgrade(OWNER);

    assert_eq!(refused.err(), Some(503));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_keeps_why_its_tailscale_failed_with_the_refusal_in_its_refusal_log() {
    let harness = harness();
    let listening = harness.listen();
    listening.tailscale.fail();

    let refused = listening.upgrade(OWNER);

    assert_eq!(refused.err(), Some(503));
    assert_eq!(
        harness.refusals(),
        vec![
            "refused a connection, as Tailscale on this machine could not say how it stands: \
             Tailscale on this machine failed: exit status: 1"
                .to_owned(),
        ]
    );
}

#[test]
fn a_listener_whose_tailscale_does_not_answer_in_time_refuses_an_upgrade() {
    let mut listening = harness().listen_with(Deadlines::Told);
    listening.tailscale.hold();
    let upgrading = listening.upgrade_waiting(OWNER);
    listening.tailscale.wait_until_asked();

    listening.passes("tailscale");

    assert_eq!(upgrading.answered().err(), Some(503));
}

#[test]
fn a_listener_that_cannot_read_the_accounts_refuses_the_owners_upgrade_and_starts_nothing() {
    let harness = harness();
    let mut listening = harness.listen();
    harness.accounts_cannot_be_read();

    let refused = listening.upgrade(OWNER).err();

    assert_eq!(refused, Some(503));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_keeps_why_it_could_not_read_the_accounts_with_the_refusal_in_its_refusal_log() {
    let harness = harness();
    let listening = harness.listen();
    harness.accounts_cannot_be_read();

    let refused = listening.upgrade(OWNER);

    assert_eq!(refused.err(), Some(503));
    assert_eq!(
        harness.refusals(),
        vec![
            "refused a connection, as this Mac's accounts could not be read: \
             No such file or directory (os error 2)"
                .to_owned()
        ]
    );
}

#[test]
fn a_listener_refuses_an_upgrade_with_no_login_before_it_asks_tailscale() {
    let listening = harness().listen();

    let refused = listening.upgrade(None);

    assert_eq!(refused.err(), Some(403));
    assert_eq!(listening.tailscale.times_asked(), 0);
}

#[test]
fn a_listener_refuses_an_upgrade_serve_forwarded_from_its_own_machine() {
    let mut listening = harness().listen();

    let refused = listening.upgrade_from_this_machine(OWNER);

    assert_eq!(refused.err(), Some(403));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_on_a_mac_with_another_account_a_person_signs_in_to_never_listens_and_says_why() {
    let harness = harness();

    let (status, said) = harness.listener_exit(&["ada", "eve"]);

    assert_eq!(
        status.code(),
        Some(0),
        "launchd starts no listener that ends on purpose"
    );
    assert!(!said.contains("listening on"), "{said}");
    let why = harness
        .last_exit()
        .expect("the listener says why it exited");
    assert!(why.contains("ada") && why.contains("eve"), "{why}");
}

#[test]
fn a_listener_on_a_mac_that_gains_an_account_a_person_signs_in_to_refuses_the_next_upgrade_and_ends()
 {
    let harness = harness();
    let mut listening = harness.listen();
    harness.accounts_are(&["ada", "eve"]);

    let refused = listening.upgrade(OWNER).err();
    let status = listening.server.exit();

    assert_eq!(refused, Some(503));
    assert_eq!(
        status.code(),
        Some(0),
        "launchd starts no listener that ends on purpose"
    );
    let why = harness
        .last_exit()
        .expect("the listener says why it exited");
    assert!(why.contains("ada") && why.contains("eve"), "{why}");
}

#[test]
fn a_listener_refuses_an_upgrade_from_another_login_before_it_counts_the_accounts() {
    let harness = harness();
    let listening = harness.listen();
    harness.accounts_are(&["ada", "eve"]);

    let refused = listening.upgrade(Some("eve@example.com")).err();

    assert_eq!(refused, Some(403));
}
