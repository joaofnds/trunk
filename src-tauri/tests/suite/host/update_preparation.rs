use serde_json::json;
use tauri::{Listener, Manager};
use trunk_lib::state::PublishedGraphs;
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::common::context::TestContext;
use crate::host::fixtures::application::boot;

#[test]
fn update_preparation_rejects_ordinary_ipc_even_with_a_flush_permit() {
    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());
    let token = app
        .state::<trunk_lib::activity::ActivityState>()
        .begin_prepare()
        .unwrap();

    let response = invoke(
        caller,
        "render_comment_preview",
        json!({ "text": "hello", "__updatePermit": token }),
    );

    assert_eq!(response.unwrap_err()["code"], "update_busy");
}

#[test]
fn update_preparation_admits_only_the_matching_flush_permit_through_ipc() {
    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());
    let state = app.state::<trunk_lib::activity::ActivityState>();
    let token = state.begin_prepare().unwrap();

    let blocked = invoke(
        caller,
        "get_draft",
        json!({ "path": "/closed", "__updatePermit": "stale" }),
    );
    let admitted = invoke(
        caller,
        "get_draft",
        json!({ "path": "/closed", "__updatePermit": token }),
    );

    assert_eq!(blocked.unwrap_err()["code"], "update_busy");
    assert_eq!(admitted.unwrap_err()["code"], "not_open");
    assert!(state.cancel_prepare(&token).is_ok());
}

#[cfg(not(feature = "drive"))]
#[test]
fn the_webview_cannot_bypass_preparation_through_window_state_persistence() {
    let host = boot(WatcherState::disabled());
    let caller = host.caller();

    let response = invoke(
        caller,
        "plugin:window-state|save_window_state",
        json!({ "flags": "invalid flags prevent a write if authorization regresses" }),
    );

    assert!(
        response
            .unwrap_err()
            .as_str()
            .unwrap()
            .contains("not allowed")
    );
}

#[test]
fn reopening_after_preparation_invalidates_graphs_and_refreshes_reviews() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).unwrap();
    let activity = app.state::<trunk_lib::activity::ActivityState>();
    // The open leaves the other worktree state's layout running, and preparation
    // waits for it.
    let token = activity.begin_drain().unwrap();
    invoke(caller, "updates_drained", json!({ "token": token })).unwrap();
    let cache = app.state::<PublishedGraphs>();
    assert!(
        trunk_lib::repo_changed::RepoChanged::completed(ctx.path().clone(), &cache)
            .graph_revision
            .is_some()
    );
    let (repo_events, repositories) = std::sync::mpsc::channel();
    app.listen_any("repo-changed", move |event| {
        repo_events
            .send(
                serde_json::from_str::<trunk_lib::repo_changed::RepoChanged>(event.payload())
                    .unwrap(),
            )
            .unwrap();
    });
    let (review_events, reviews) = std::sync::mpsc::channel();
    app.listen_any("reviews-changed", move |_| {
        review_events.send(()).unwrap();
    });

    assert!(trunk_lib::resume_after_update(app.handle()).is_err());
    activity.cancel_prepare(&token).unwrap();
    trunk_lib::resume_after_update(app.handle()).unwrap();

    assert_eq!(
        trunk_lib::repo_changed::RepoChanged::completed(ctx.path().clone(), &cache).graph_revision,
        None
    );
    assert_eq!(
        repositories.try_recv().unwrap(),
        trunk_lib::repo_changed::RepoChanged::whole_repo(ctx.path().clone())
    );
    assert_eq!(reviews.try_recv(), Ok(()));
}
