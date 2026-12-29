use serde_json::{Value, json};
use trunk_lib::headless::{Caller, Headless};
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::common::context::TestContext;
use crate::host::fixtures::application::boot;

pub(super) fn with_a_staged_file() -> TestContext {
    let context = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("First")
        .with_remote("origin")
        .with_branch("topic")
        .build();
    context.write("b.txt", "two");
    context.stage_file("b.txt").unwrap();

    context
}

pub(super) fn open(context: &TestContext) -> Headless {
    let host = boot(WatcherState::disabled());
    invoke(
        host.caller(),
        "open_repo",
        json!({ "path": context.path() }),
    )
    .unwrap();

    host
}

pub(super) fn commit(caller: &Caller, context: &TestContext) -> Result<Value, Value> {
    invoke(
        caller,
        "create_commit",
        json!({ "path": context.path(), "subject": "Second" }),
    )
}

pub(super) fn break_the_graph_in(context: &TestContext, hook: &str) {
    let branch = context.repo_path().join(".git/refs/heads/broken");
    let absent = "1".repeat(40);
    context.install_hook(hook, &format!("echo {absent} > '{}'", branch.display()));
}
