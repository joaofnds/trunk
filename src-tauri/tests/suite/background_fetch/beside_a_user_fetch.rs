mod user_fetches;

use serde_json::json;

use crate::background_fetch::fixtures::blocked_fetch::BlockedFetch;
use crate::background_fetch::fixtures::remotes::RemoteFixture;
use user_fetches::user_fetch_behind;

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
