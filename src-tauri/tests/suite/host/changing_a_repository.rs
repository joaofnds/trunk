use serde_json::{Value, json};
use trunk_lib::headless::{Caller, Headless};
use trunk_lib::repo_changed::{RepoChanged, WhatChanged};
use trunk_lib::watcher::WatcherState;

use crate::common::application::{announced_changes, invoke};
use crate::common::context::TestContext;
use crate::host::fixtures::application::{boot, graph_revision};
use crate::host::fixtures::repositories::diverged_on_one_line;
use trunk_git::test_repo::PausedHook;

fn with_a_staged_file() -> TestContext {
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

fn open(ctx: &TestContext) -> Headless {
    let host = boot(WatcherState::disabled());
    invoke(host.caller(), "open_repo", json!({ "path": ctx.path() })).unwrap();

    host
}

fn commit(caller: &Caller, ctx: &TestContext) -> Result<Value, Value> {
    invoke(
        caller,
        "create_commit",
        json!({ "path": ctx.path(), "subject": "Second" }),
    )
}

fn break_the_graph_in(ctx: &TestContext, hook: &str) {
    let branch = ctx.repo_path().join(".git/refs/heads/broken");
    let absent = "1".repeat(40);
    ctx.install_hook(hook, &format!("echo {absent} > '{}'", branch.display()));
}

mod when_the_graph_will_not_read_after_the_change {
    use super::*;

    #[test]
    fn a_commit_answers_that_it_landed() {
        let ctx = with_a_staged_file();
        break_the_graph_in(&ctx, "post-commit");
        let host = open(&ctx);

        let committed = commit(host.caller(), &ctx);

        assert_eq!(ctx.get_head_commit_message().unwrap().message, "Second\n");
        assert_eq!(committed, Ok(Value::Null));
    }

    #[test]
    fn a_push_answers_that_it_landed() {
        let ctx = with_a_staged_file();
        break_the_graph_in(&ctx, "pre-push");
        let host = open(&ctx);

        let pushed = invoke(
            host.caller(),
            "publish_branch",
            json!({ "path": ctx.path(), "remote": "origin", "branch": "topic" }),
        );

        assert_eq!(pushed, Ok(Value::Null));
    }

    #[test]
    fn the_window_hears_of_the_change_with_no_graph_to_show_for_it() {
        let ctx = with_a_staged_file();
        break_the_graph_in(&ctx, "post-commit");
        let host = open(&ctx);
        let changes = announced_changes(host.app());

        let _ = commit(host.caller(), &ctx);

        assert_eq!(
            changes.try_recv().unwrap(),
            RepoChanged {
                repo: ctx.path().clone(),
                change: WhatChanged::Command { revision: None }
            }
        );
    }
}

#[test]
fn the_window_hears_of_what_a_pick_left_when_it_stopped_on_a_conflict() {
    let (ctx, side) = diverged_on_one_line();
    let host = open(&ctx);
    let changes = announced_changes(host.app());

    let picked = invoke(
        host.caller(),
        "cherry_pick",
        json!({ "path": ctx.path(), "oid": side }),
    );

    assert_eq!(
        picked,
        Ok(json!({ "kind": "stopped", "operation": "cherry_pick", "commit": side }))
    );
    let revision = graph_revision(host.app(), &ctx);
    assert!(revision.is_some());
    assert_eq!(
        changes.try_recv(),
        Ok(RepoChanged {
            repo: ctx.path().clone(),
            change: WhatChanged::Command { revision }
        })
    );
}

#[test]
fn a_commit_that_lands_after_its_repository_closed_answers_that_it_landed() {
    let ctx = with_a_staged_file();
    let hook = PausedHook::install(&ctx, "pre-commit");
    let host = open(&ctx);
    let caller = host.caller();

    let committed = std::thread::scope(|scope| {
        let running = scope.spawn(|| commit(caller, &ctx));
        hook.wait_until_started();
        invoke(caller, "close_repo", json!({ "path": ctx.path() })).unwrap();
        hook.let_go();
        running.join().unwrap()
    });

    assert_eq!(committed, Ok(Value::Null));
}

/// Where hiding a branch waits for the commit, the test fails by never ending, since the
/// hook is let go only once the branch is hidden.
#[test]
fn a_branch_is_hidden_while_a_commit_waits_for_its_hook() {
    let ctx = with_a_staged_file();
    let hook = PausedHook::install(&ctx, "pre-commit");
    let host = open(&ctx);
    let caller = host.caller();

    let hidden = std::thread::scope(|scope| {
        let running = scope.spawn(|| commit(caller, &ctx));
        hook.wait_until_started();
        let hidden = invoke(
            caller,
            "set_ref_visibility",
            json!({
                "path": ctx.path(),
                "visibility": { "hiddenRefs": ["refs/heads/topic"] },
                "loaded": 200
            }),
        );
        hook.let_go();
        running.join().unwrap().unwrap();
        hidden
    });

    assert!(hidden.is_ok(), "{hidden:?}");
}
