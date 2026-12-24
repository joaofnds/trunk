//! A command on a repository that is not open answers `not_open`, whichever of the two
//! ways it opens one.

use serde_json::{Value, json};
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::host::fixtures::application::boot;

fn refusal(command: &str, args: Value) -> Value {
    let host = boot(WatcherState::disabled());

    invoke(host.caller(), command, args).unwrap_err()["code"].clone()
}

#[test]
fn a_remote_command_reports_not_open_for_an_unregistered_repo() {
    let refused = refusal("git_fetch", json!({ "path": "/not/a/registered/repo" }));

    assert_eq!(refused, "not_open");
}

#[test]
fn a_command_reports_not_open_for_an_unregistered_repo() {
    let refused = refusal(
        "refresh_commit_graph",
        json!({ "path": "/not/a/registered/repo", "loaded": 0, "shownRevision": null }),
    );

    assert_eq!(refused, "not_open");
}
