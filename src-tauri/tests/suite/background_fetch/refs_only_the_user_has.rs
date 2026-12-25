use serde_json::json;

use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::{RemoteFixture, remote_outcome};

#[test]
fn a_tag_stays_where_the_user_has_pruning_take_tags_too() {
    let fixture = RemoteFixture::new();
    fixture
        .clone()
        .reference("refs/tags/mine", fixture.root, false, "fixture")
        .unwrap();
    fixture.set("fetch.pruneTags", "true");
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());

    harness.fetch(fixture.clone.path());

    assert_eq!(
        fixture.clone().refname_to_id("refs/tags/mine").unwrap(),
        fixture.root
    );
}

#[test]
fn a_note_stays_where_the_remotes_notes_are_fetched_over_the_users() {
    let fixture = RemoteFixture::new();
    fixture
        .clone()
        .reference("refs/notes/mine", fixture.root, false, "fixture")
        .unwrap();
    fixture.also_fetch("+refs/notes/*:refs/notes/*");
    let update = fixture.advance_main();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());

    let report = harness.fetch(fixture.clone.path());

    assert_eq!(remote_outcome(&report, "origin")["outcome"], "changed");
    assert_eq!(fixture.seen_main(), Some(update));
    assert_eq!(
        fixture.clone().refname_to_id("refs/notes/mine").unwrap(),
        fixture.root
    );
}

#[test]
fn a_remote_fetched_over_the_users_branches_is_left_to_the_user() {
    let fixture = RemoteFixture::new();
    fixture.add_remote("mirror");
    fixture.set("remote.mirror.fetch", "+refs/*:refs/*");
    fixture
        .clone()
        .reference("refs/heads/unpushed", fixture.existing, false, "fixture")
        .unwrap();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());

    let report = harness.fetch(fixture.clone.path());

    let checked: Vec<_> = report["remotes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|remote| &remote["remote"])
        .collect();
    assert_eq!(checked, [&json!("origin")]);
    assert_eq!(
        fixture
            .clone()
            .refname_to_id("refs/heads/unpushed")
            .unwrap(),
        fixture.existing
    );
}
