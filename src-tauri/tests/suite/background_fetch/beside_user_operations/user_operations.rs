use serde_json::{Value, json};

use super::USER_MS;
use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::{RemoteFixture, remote_outcome};

const BACKGROUND_MS: u64 = 10_000;

pub(super) fn fetched_by_the_user() -> (RemoteFixture, Harness, Value) {
    let fixture = RemoteFixture::new();
    let repo = fixture.clone();
    repo.remote_set_url("origin", &fixture.missing_address())
        .unwrap();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    harness.set_time_ms(BACKGROUND_MS);
    let failed = harness.fetch(fixture.clone.path());
    assert_eq!(remote_outcome(&failed, "origin")["outcome"], "failed");
    repo.remote_set_url("origin", fixture.address()).unwrap();
    harness.set_time_ms(USER_MS);
    let report = harness
        .invoke("git_fetch", json!({ "path": fixture.path() }))
        .unwrap();

    (fixture, harness, report)
}

pub(super) struct Pulled {
    pub(super) fixture: RemoteFixture,
    pub(super) harness: Harness,
    pub(super) before: Value,
    pub(super) report: Value,
}

pub(super) fn pulled() -> Pulled {
    let fixture = RemoteFixture::new();
    fixture.add_missing_remote("z-failed");
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());
    harness.set_time_ms(BACKGROUND_MS);
    let before = harness.fetch(fixture.clone.path());
    fixture.advance_main();
    harness.set_time_ms(USER_MS);
    let mut pulled = harness
        .invoke(
            "git_pull",
            json!({ "path": fixture.path(), "strategy": "ff-only" }),
        )
        .unwrap();

    Pulled {
        fixture,
        harness,
        before,
        report: pulled["fetched"].take(),
    }
}
