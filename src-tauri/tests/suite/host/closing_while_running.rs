use serde_json::{Value, json};
use trunk_git::test_repo::RemoteCommit;
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::common::context::TestContext;
use crate::host::fixtures::application::boot;

/// A repository with one commit its remote lacks, so `git_push` has work to do.
fn ahead_of_origin() -> TestContext {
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

/// A repository whose remote has a commit it lacks, so `git_pull` and `git_fetch` have
/// work to do.
fn behind_origin() -> TestContext {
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

/// Starts `command`, runs `close` once the `hook` it reaches has started, and returns
/// the command's answer.
fn closed_while_running(
    ctx: &TestContext,
    command: &str,
    hook: &str,
    close: &str,
) -> Result<Value, Value> {
    let hook = crate::common::hooks::PausedHook::install(ctx, hook);
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).expect("open the repository");

    std::thread::scope(|scope| {
        let running = scope.spawn(|| invoke(caller, command, json!({ "path": ctx.path() })));
        hook.wait_until_started();
        invoke(caller, close, json!({ "path": ctx.path() })).expect("close it");
        hook.let_go_if_still_running();
        running.join().unwrap()
    })
}

fn push_closed_by(ctx: &TestContext, close: &str) -> Result<Value, Value> {
    closed_while_running(ctx, "git_push", "pre-push", close)
}

fn origin_main(ctx: &TestContext) -> git2::Oid {
    git2::Repository::open(ctx.repo_path().join("origin.git"))
        .unwrap()
        .refname_to_id("refs/heads/main")
        .unwrap()
}

/// Closing a tab is not a cancel: the push the user started still reaches the remote.
/// A pull stopped partway can leave a rebase half done, so only a force close stops one.
#[test]
fn closing_a_repository_lets_the_push_it_started_finish() {
    let ctx = ahead_of_origin();

    let pushed = push_closed_by(&ctx, "close_repo");

    assert_eq!(
        Some(origin_main(&ctx)),
        ctx.repo().head().unwrap().target(),
        "the command answered {pushed:?}"
    );
}

#[test]
fn a_push_that_lands_after_its_repository_closed_answers_that_it_landed() {
    let ctx = ahead_of_origin();

    let pushed = push_closed_by(&ctx, "close_repo");

    assert_eq!(pushed, Ok(Value::Null));
}

#[test]
fn a_pull_that_lands_after_its_repository_closed_answers_that_it_landed() {
    let ctx = behind_origin();

    let pulled = closed_while_running(&ctx, "git_pull", "post-merge", "close_repo");

    assert_eq!(pulled, Ok(Value::Null));
    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join("b.txt")).unwrap(),
        "two"
    );
}

#[test]
fn a_pull_with_an_unknown_strategy_is_refused_before_it_runs() {
    let ctx = behind_origin();
    let before = ctx.repo().head().unwrap().target();
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": ctx.path() })).expect("open the repository");

    let pulled = invoke(
        caller,
        "git_pull",
        json!({ "path": ctx.path(), "strategy": "octopus" }),
    );

    assert!(pulled.is_err(), "the pull ran and answered {pulled:?}");
    assert_eq!(ctx.repo().head().unwrap().target(), before);
}

#[test]
fn a_fetch_that_lands_after_its_repository_closed_answers_that_it_landed() {
    let ctx = behind_origin();

    let fetched = closed_while_running(&ctx, "git_fetch", "reference-transaction", "close_repo");

    assert_eq!(fetched, Ok(Value::Null));
}

#[test]
fn force_closing_a_repository_stops_the_push_it_started() {
    let ctx = ahead_of_origin();
    let before = origin_main(&ctx);

    let pushed = push_closed_by(&ctx, "force_close_repo");

    assert_eq!(origin_main(&ctx), before, "the command answered {pushed:?}");
    assert_eq!(pushed.unwrap_err()["code"], "cancelled");
}
