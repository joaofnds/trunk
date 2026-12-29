use std::path::Path;

use trunk_git::repository::shared_directory;
use trunk_lib::remote_ops::{RemoteReservation, RemoteTarget};
use trunk_lib::repo_changed::{RepoChanged, WhatChanged};
use trunk_lib::state::RunningOp;

use crate::background_fetch::fixtures::graph::revision_of;
use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::RemoteFixture;

pub(super) fn assert_changed_once(
    harness: &Harness,
    path: &Path,
    before: &trunk_git::graph_input::GraphSnapshot,
) {
    let after = harness.snapshot(path);
    assert!(
        !after.same_capture_as(before),
        "a changed remote must replace the cached capture"
    );

    let graph = harness.graph(path);
    let changes = harness.changes();
    assert_eq!(
        changes,
        vec![RepoChanged {
            repo: path.to_str().unwrap().into(),
            change: WhatChanged::Refs {
                revision: revision_of(&graph),
                worktree_context_changed: false,
            },
        }]
    );

    assert!(
        harness.reconcile(path).is_none(),
        "a later duplicate ref report must not rebuild the graph"
    );
    assert!(
        harness.snapshot(path).same_capture_as(&after),
        "cached consumption must preserve the published capture"
    );
}

pub(super) fn write_a_branch(fixture: &RemoteFixture) {
    fixture
        .clone()
        .reference(
            "refs/heads/terminal",
            fixture.root,
            false,
            "terminal update",
        )
        .unwrap();
}

pub(super) fn hold_the_repository<'op>(
    running: &'op RunningOp,
    fixture: &RemoteFixture,
) -> RemoteReservation<'op> {
    let common = shared_directory(&fixture.clone()).unwrap();
    tauri::async_runtime::block_on(RemoteReservation::acquire_foreground_when_free(
        &running.0,
        RemoteTarget {
            path: &fixture.path(),
            common: &common,
        },
        || true,
    ))
    .unwrap()
}
