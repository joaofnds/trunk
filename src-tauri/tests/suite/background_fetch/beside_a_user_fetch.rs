use serde_json::{Value, json};
use std::thread::{self, JoinHandle};

use crate::background_fetch::fixtures::blocked_fetch::BlockedFetch;
use crate::background_fetch::fixtures::remotes::RemoteFixture;
use crate::common::application::invoke;

/// Start a user fetch of the repository a background fetch holds, and return once it waits.
fn user_fetch_behind(blocked: &BlockedFetch) -> JoinHandle<Result<Value, Value>> {
    let caller = blocked.harness.caller();
    let path = blocked.path().to_owned();
    let user = thread::spawn(move || invoke(&caller, "git_fetch", json!({ "path": path })));
    blocked.until_another_waits();
    user
}

#[test]
fn a_user_fetch_started_during_a_background_fetch_runs_once_it_ends() {
    let mut blocked = BlockedFetch::at_a_remote(RemoteFixture::with_a_blocked_remote());
    let user = user_fetch_behind(&blocked);

    blocked.release();

    let user = user.join().unwrap();
    assert!(user.is_ok(), "{user:?}");
}

#[test]
fn cancelling_a_user_fetch_that_waits_leaves_the_background_fetch_running() {
    let blocked = BlockedFetch::at_a_remote(RemoteFixture::with_a_blocked_remote());
    let user = user_fetch_behind(&blocked);

    blocked
        .harness
        .invoke("cancel_remote_op", json!({ "path": blocked.path() }))
        .unwrap();

    assert_eq!(user.join().unwrap().unwrap_err()["code"], "cancelled");
    assert!(blocked.holds_the_repository());
}
