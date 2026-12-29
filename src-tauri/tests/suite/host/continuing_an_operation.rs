mod histories;

use serde_json::json;
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::common::context::TestContext;
use crate::host::fixtures::application::{boot, graph_revision};
use crate::host::fixtures::repositories::diverged_on_one_line;
use histories::oldest_commit_oid;

#[test]
fn get_rebase_todo_returns_the_wrapper_shape_over_ipc() {
    let context = TestContext::builder()
        .with_file("a.txt", "a")
        .with_commit_at("First", 1_700_000_000)
        .with_file("b.txt", "b")
        .with_commit_at("Second", 1_700_086_400)
        .with_file("c.txt", "c")
        .with_commit_at("Third", 1_700_172_800)
        .with_file("d.txt", "d")
        .with_commit_at("Fourth", 1_700_259_200)
        .build();
    let root = oldest_commit_oid(&context);
    context
        .repo()
        .reference("refs/heads/base", root.parse().unwrap(), false, "")
        .unwrap();
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": context.path() })).expect("open the repository");

    let todo = invoke(
        caller,
        "get_rebase_todo",
        json!({ "path": context.path(), "target": { "kind": "branch", "refName": "refs/heads/base" } }),
    )
    .expect("list the rebase todo");

    assert_eq!(todo["base_oid"], json!(root));
    assert_eq!(todo["base_branch"], json!("base"));
    assert_eq!(
        todo["source"],
        json!({ "ref_name": "refs/heads/main", "tip_oid": context.repo().head().unwrap().target().unwrap().to_string() }),
    );
    let summaries: Vec<&str> = todo["items"]
        .as_array()
        .expect("items is an array")
        .iter()
        .map(|item| item["summary"].as_str().expect("a summary"))
        .collect();
    assert_eq!(summaries, vec!["Second", "Third", "Fourth"]);
}

#[test]
fn continuing_a_resolved_pick_asks_for_its_message_without_rebuilding_the_graph() {
    let (context, side) = diverged_on_one_line();
    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());
    invoke(caller, "open_repo", json!({ "path": context.path() })).unwrap();
    invoke(
        caller,
        "cherry_pick",
        json!({ "path": context.path(), "oid": side }),
    )
    .unwrap();
    context.write("f.txt", "resolved\n");
    context.mark_resolved("f.txt").unwrap();
    let before = graph_revision(app, &context);

    let conclusion = invoke(
        caller,
        "cherry_pick_continue",
        json!({ "path": context.path(), "message": null }),
    );

    assert_eq!(conclusion, Ok(json!({ "kind": "needs_message" })));
    assert_eq!(graph_revision(app, &context), before);
}

#[test]
fn continuing_a_staged_revert_asks_for_its_message_without_rebuilding_the_graph() {
    let context = TestContext::builder()
        .with_file("f.txt", "one\n")
        .with_commit("First")
        .with_file("f.txt", "two\n")
        .with_commit("Second")
        .build();
    let second = context.resolve_ref("HEAD").unwrap();
    let host = boot(WatcherState::disabled());
    let (app, caller) = (host.app(), host.caller());
    invoke(caller, "open_repo", json!({ "path": context.path() })).unwrap();
    invoke(
        caller,
        "revert_commit_begin",
        json!({ "path": context.path(), "oid": second }),
    )
    .unwrap();
    let before = graph_revision(app, &context);

    let conclusion = invoke(
        caller,
        "revert_continue",
        json!({ "path": context.path(), "message": null }),
    );

    assert_eq!(conclusion, Ok(json!({ "kind": "needs_message" })));
    assert_eq!(graph_revision(app, &context), before);
}
