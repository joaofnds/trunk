use serde_json::{Value, json};
use trunk_git::test_repo::RemoteCommit;
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::common::context::TestContext;
use crate::host::fixtures::application::boot;

pub(super) fn ahead_of_origin() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("First")
        .with_remote("origin")
        .with_tracking("origin", "main")
        .with_pushed("origin", "main")
        .with_file("b.txt", "two")
        .with_commit("Second")
        .build()
}

pub(super) fn behind_origin() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("First")
        .with_remote("origin")
        .with_tracking("origin", "main")
        .with_pushed("origin", "main")
        .with_remote_commit(RemoteCommit {
            remote: "origin".into(),
            branch: "main".into(),
            path: "b.txt".into(),
            content: "two".into(),
            message: "Second".into(),
        })
        .build()
}

pub(super) fn closed_while_running(
    context: &TestContext,
    command: &str,
    hook: &str,
    close: &str,
) -> Result<Value, Value> {
    let hook = trunk_git::test_repo::PausedHook::install(context, hook);
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": context.path() })).expect("open the repository");

    std::thread::scope(|scope| {
        let running = scope.spawn(|| invoke(caller, command, json!({ "path": context.path() })));
        hook.wait_until_started();
        invoke(caller, close, json!({ "path": context.path() })).expect("close it");
        hook.let_go_if_still_running();

        running.join().unwrap()
    })
}

pub(super) fn push_closed_by(context: &TestContext, close: &str) -> Result<Value, Value> {
    closed_while_running(context, "git_push", "pre-push", close)
}

pub(super) fn origin_main(context: &TestContext) -> git2::Oid {
    git2::Repository::open(context.repo_path().join("origin.git"))
        .unwrap()
        .refname_to_id("refs/heads/main")
        .unwrap()
}
