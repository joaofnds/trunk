use serde_json::json;
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::common::context::TestContext;
use crate::host::fixtures::application::boot;

#[test]
fn answers_with_the_commit_a_second_undo_would_take_back() {
    let context = TestContext::builder()
        .with_file("f.txt", "one\n")
        .with_commit("First")
        .with_file("f.txt", "two\n")
        .with_commit("Second")
        .with_file("f.txt", "three\n")
        .with_commit("Third")
        .build();
    let second = context.resolve_ref("HEAD~1").unwrap();
    let third = context.resolve_ref("HEAD").unwrap();
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": context.path() })).unwrap();

    let undo = invoke(
        caller,
        "undo_commit",
        json!({ "path": context.path(), "expectedHeadOid": third }),
    );

    assert_eq!(
        undo,
        Ok(json!({
            "head_oid": second,
            "undone_oid": third,
            "next_to_undo": { "summary": "Second" },
        }))
    );
}
