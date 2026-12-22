use serde_json::json;

use super::*;

#[test]
fn a_machine_a_change_must_mend_is_told_as_one() {
    let failure = reach::needing_a_change("Trunk's background service there stopped");

    let told = serde_json::to_value(Notice::not_connected("delta", Some(&failure))).unwrap();

    assert_eq!(
        told,
        json!({ "machine": "delta", "connected": false, "reason": "Trunk's background service there stopped", "needs_a_change": true })
    );
}

#[test]
fn a_change_a_server_reported_reaches_the_window_as_the_watcher_writes_it() {
    let reported = RepoChanged {
        paths: vec!["a.txt".into()],
        ..RepoChanged::whole_repo("tailnet://delta/Users/ada/trunk")
    };

    let told = serde_json::to_value(Notice::of(reported.clone())).unwrap();

    assert_eq!(told, serde_json::to_value(reported).unwrap());
}
