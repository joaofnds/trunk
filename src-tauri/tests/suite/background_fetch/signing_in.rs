use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::private_remote::PrivateRemote;
use crate::background_fetch::fixtures::remotes::{RemoteFixture, remote_outcome};
use crate::common::program::write_program;

#[test]
fn the_users_credential_helper_signs_in_to_a_private_remote() {
    let fixture = RemoteFixture::new();
    let update = fixture.advance_main();
    let private = PrivateRemote::serving(fixture.remote.path());
    fixture.move_origin_to(&private.url());
    fixture.sign_in_with("!f() { echo username=fetcher; echo password=secret; }; f");
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());

    let report = harness.fetch(fixture.clone.path());

    assert_eq!(remote_outcome(&report, "origin")["outcome"], "changed");
    assert_eq!(fixture.seen_main(), Some(update));
}

#[test]
fn a_remote_nothing_can_sign_in_to_fails_without_asking_the_user() {
    let fixture = RemoteFixture::new();
    let private = PrivateRemote::serving(fixture.remote.path());
    fixture.move_origin_to(&private.url());
    fixture.sign_in_with("");
    let programs = tempfile::tempdir().unwrap();
    let asked = programs.path().join("asked");
    let ask = programs.path().join("ask");
    write_program(&ask, &format!("#!/bin/sh\n: > '{}'\n", asked.display()));
    let mut config = fixture.clone().config().unwrap();
    config
        .set_str("core.askPass", ask.to_str().unwrap())
        .unwrap();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());

    let report = harness.fetch(fixture.clone.path());

    let origin = remote_outcome(&report, "origin");
    assert_eq!(origin["outcome"], "failed");
    assert_eq!(origin["error_code"], "auth_failure");
    assert!(!asked.exists(), "the user was asked to sign in");
}
