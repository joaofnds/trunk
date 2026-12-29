use serde_json::{Value, json};
use tauri::Manager;
use trunk_lib::state::PublishedGraphs;
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::common::context::TestContext;
use crate::host::fixtures::application::boot;

/// `create_commit` publishes the rebuilt graph to `PublishedGraphs`, and `get_commit_graph`
/// reads only that cache. Reading the graph straight after the commit, with no
/// `repo-changed` refresh in between, is the one place the insert is the only
/// thing that could have delivered the new row.
#[test]
fn create_commit_puts_its_own_commit_in_the_graph_cache() {
    let context = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit_at("First", 1_700_000_000)
        .build();
    std::fs::write(context.repo_path().join("b.txt"), "b").expect("write an untracked file");
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": context.path() })).expect("open the repository");
    invoke(caller, "stage_all", json!({ "path": context.path() })).expect("stage everything");

    invoke(
        caller,
        "create_commit",
        json!({ "path": context.path(), "subject": "Add b", "body": null }),
    )
    .expect("commit the staged change");

    let graph = invoke(
        caller,
        "get_commit_graph",
        json!({ "path": context.path(), "offset": 0 }),
    )
    .expect("read the graph");
    let summaries: Vec<&str> = graph["commits"]
        .as_array()
        .expect("commits is an array")
        .iter()
        .map(|commit| commit["summary"].as_str().expect("a summary"))
        .collect();
    assert_eq!(summaries, vec!["Add b", "First"]);
}

#[test]
fn paging_through_a_hidden_branch_tip_returns_null() {
    let context = TestContext::builder()
        .with_file("root.txt", "root")
        .with_commit("root")
        .with_branch("topic")
        .checkout("topic")
        .with_file("topic.txt", "topic")
        .with_commit("topic tip")
        .checkout("main")
        .build();
    let topic = context.repo().refname_to_id("refs/heads/topic").unwrap();
    let root = context.repo().refname_to_id("refs/heads/main").unwrap();
    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());
    invoke(caller, "open_repo", json!({ "path": context.path() })).unwrap();
    let filtered = invoke(
        caller,
        "set_ref_visibility",
        json!({
            "path": context.path(),
            "visibility": { "hiddenRefs": ["refs/heads/topic"] },
            "loaded": 200
        }),
    )
    .unwrap();
    let capture = app
        .state::<PublishedGraphs>()
        .snapshot(context.path())
        .unwrap();
    assert!(capture.captured_commits().contains_key(&topic));

    let targeted = invoke(
        caller,
        "get_commit_graph",
        json!({
            "path": context.path(),
            "offset": 0,
            "through": topic.to_string(),
            "revision": filtered["revision"]
        }),
    );
    let ordinary = invoke(
        caller,
        "get_commit_graph",
        json!({ "path": context.path(), "offset": 0, "revision": filtered["revision"] }),
    );

    assert_eq!(targeted, Ok(Value::Null));
    let ordinary = ordinary.unwrap();
    assert_eq!(ordinary["revision"], filtered["revision"]);
    let commits = ordinary["commits"].as_array().unwrap();
    assert_eq!(commits.len(), 1);
    assert_eq!(commits[0]["oid"], root.to_string());
}

#[test]
fn search_rejects_the_revision_from_before_a_branch_was_hidden() {
    let context = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("root")
        .with_branch("topic")
        .checkout("topic")
        .with_file("topic.txt", "topic")
        .with_commit("exclusive change")
        .checkout("main")
        .build();
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": context.path() })).unwrap();
    let shown = invoke(
        caller,
        "get_commit_graph",
        json!({ "path": context.path(), "offset": 0 }),
    )
    .unwrap();
    let search = |revision: &Value| {
        invoke(
            caller,
            "search_commits",
            json!({ "path": context.path(), "query": "exclusive", "revision": revision }),
        )
    };
    assert_eq!(
        search(&shown["revision"])
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let replacement = invoke(
        caller,
        "set_ref_visibility",
        json!({
            "path": context.path(),
            "visibility": { "hiddenRefs": ["refs/heads/topic"] },
            "loaded": 200
        }),
    )
    .unwrap();
    let obsolete = search(&shown["revision"]);

    assert_ne!(shown["revision"], replacement["revision"]);
    assert_eq!(obsolete.unwrap_err()["code"], "graph_changed");
    assert_eq!(search(&replacement["revision"]), Ok(json!([])));
}
