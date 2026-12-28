use serde_json::{Value, json};
use trunk_lib::repo_changed::{RepoChanged, WhatChanged};

use crate::background_fetch::fixtures::blocked_fetch::BlockedFetch;
use crate::background_fetch::fixtures::remotes::RemoteFixture;

pub(super) fn assert_reported_during_the_fetch(change: &RepoChanged, blocked: &BlockedFetch) {
    assert_eq!(change.repo, *blocked.path());
    assert!(matches!(change.change, WhatChanged::Files { .. }));
    assert!(
        blocked.holds_the_repository(),
        "a local change must be delivered before the fetch reservation is released"
    );
}

pub(super) fn edit_readme(fixture: &RemoteFixture) {
    std::fs::write(fixture.clone.path().join("README.md"), "edited\n").unwrap();
}

pub(super) fn status(blocked: &BlockedFetch) -> Value {
    blocked
        .harness
        .invoke(
            "get_status",
            json!({ "path": blocked.path(), "ignoreWhitespace": false }),
        )
        .unwrap()
}

pub(super) fn answer(blocked: &BlockedFetch, command: &str) -> Value {
    blocked
        .harness
        .invoke(command, json!({ "path": blocked.path() }))
        .unwrap()
}

pub(super) fn refreshed_graph(blocked: &BlockedFetch) -> Value {
    blocked
        .harness
        .invoke(
            "refresh_commit_graph",
            json!({ "path": blocked.path(), "loaded": 200, "shownRevision": 0 }),
        )
        .unwrap()
}
