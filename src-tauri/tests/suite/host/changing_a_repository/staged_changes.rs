use serde_json::{Value, json};
use trunk_lib::headless::{Caller, Headless};
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::common::context::TestContext;
use crate::host::fixtures::application::boot;

pub(super) fn with_a_staged_file() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("First")
        .with_remote("origin")
        .with_branch("topic")
        .build();
    std::fs::write(ctx.repo_path().join("b.txt"), "two").unwrap();
    ctx.stage_file("b.txt").unwrap();

    ctx
}

pub(super) fn open(ctx: &TestContext) -> Headless {
    let host = boot(WatcherState::disabled());
    invoke(host.caller(), "open_repo", json!({ "path": ctx.path() })).unwrap();

    host
}

pub(super) fn commit(caller: &Caller, ctx: &TestContext) -> Result<Value, Value> {
    invoke(
        caller,
        "create_commit",
        json!({ "path": ctx.path(), "subject": "Second" }),
    )
}

pub(super) fn break_the_graph_in(ctx: &TestContext, hook: &str) {
    let branch = ctx.repo_path().join(".git/refs/heads/broken");
    let absent = "1".repeat(40);
    ctx.install_hook(hook, &format!("echo {absent} > '{}'", branch.display()));
}
