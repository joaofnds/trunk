mod staged_changes;

use serde_json::{Value, json};
use trunk_lib::repo_changed::{RepoChanged, WhatChanged};

use crate::common::application::{announced_changes, invoke};
use crate::host::fixtures::application::graph_revision;
use crate::host::fixtures::repositories::diverged_on_one_line;
use staged_changes::{break_the_graph_in, commit, open, with_a_staged_file};
use trunk_git::test_repo::PausedHook;

mod when_the_graph_will_not_read_after_the_change {
    use super::*;

    #[test]
    fn a_commit_answers_that_it_landed() {
        let context = with_a_staged_file();
        break_the_graph_in(&context, "post-commit");
        let host = open(&context);

        let committed = commit(host.caller(), &context);

        assert_eq!(
            context.get_head_commit_message().unwrap().message,
            "Second\n"
        );
        assert_eq!(committed, Ok(Value::Null));
    }

    #[test]
    fn a_push_answers_that_it_landed() {
        let context = with_a_staged_file();
        break_the_graph_in(&context, "pre-push");
        let host = open(&context);

        let pushed = invoke(
            host.caller(),
            "publish_branch",
            json!({ "path": context.path(), "remote": "origin", "branch": "topic" }),
        );

        assert_eq!(pushed, Ok(Value::Null));
    }

    #[test]
    fn the_window_hears_of_the_change_with_no_graph_to_show_for_it() {
        let context = with_a_staged_file();
        break_the_graph_in(&context, "post-commit");
        let host = open(&context);
        let changes = announced_changes(host.app());

        let _ = commit(host.caller(), &context);

        assert_eq!(
            changes.try_recv().unwrap(),
            RepoChanged {
                repo: context.path().clone(),
                change: WhatChanged::Command { revision: None }
            }
        );
    }
}

#[test]
fn the_window_hears_of_what_a_pick_left_when_it_stopped_on_a_conflict() {
    let (context, side) = diverged_on_one_line();
    let host = open(&context);
    let changes = announced_changes(host.app());

    let picked = invoke(
        host.caller(),
        "cherry_pick",
        json!({ "path": context.path(), "oid": side }),
    );

    assert_eq!(
        picked,
        Ok(json!({ "kind": "stopped", "operation": "cherry_pick", "commit": side }))
    );
    let revision = graph_revision(host.app(), &context);
    assert!(revision.is_some());
    assert_eq!(
        changes.try_recv(),
        Ok(RepoChanged {
            repo: context.path().clone(),
            change: WhatChanged::Command { revision }
        })
    );
}

#[test]
fn a_commit_that_lands_after_its_repository_closed_answers_that_it_landed() {
    let context = with_a_staged_file();
    let hook = PausedHook::install(&context, "pre-commit");
    let host = open(&context);
    let caller = host.caller();

    let committed = std::thread::scope(|scope| {
        let running = scope.spawn(|| commit(caller, &context));
        hook.wait_until_started();
        invoke(caller, "close_repo", json!({ "path": context.path() })).unwrap();
        hook.let_go();

        running.join().unwrap()
    });

    assert_eq!(committed, Ok(Value::Null));
}

/// Where hiding a branch waits for the commit, the test fails by never ending, since the
/// hook is let go only once the branch is hidden.
#[test]
fn a_branch_is_hidden_while_a_commit_waits_for_its_hook() {
    let context = with_a_staged_file();
    let hook = PausedHook::install(&context, "pre-commit");
    let host = open(&context);
    let caller = host.caller();

    let hidden = std::thread::scope(|scope| {
        let running = scope.spawn(|| commit(caller, &context));
        hook.wait_until_started();
        let hidden = invoke(
            caller,
            "set_ref_visibility",
            json!({
                "path": context.path(),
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
