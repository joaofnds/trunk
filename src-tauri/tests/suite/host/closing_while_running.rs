mod closed_repositories;

use serde_json::{Value, json};
use trunk_lib::watcher::WatcherState;

use crate::common::application::invoke;
use crate::host::fixtures::application::boot;
use closed_repositories::{
    ahead_of_origin, behind_origin, closed_while_running, origin_main, push_closed_by,
};

#[test]
fn closing_a_repository_lets_the_push_it_started_finish() {
    let context = ahead_of_origin();

    let pushed = push_closed_by(&context, "close_repo");

    assert_eq!(
        Some(origin_main(&context)),
        context.repo().head().unwrap().target(),
        "the command answered {pushed:?}"
    );
}

#[test]
fn a_push_that_lands_after_its_repository_closed_answers_that_it_landed() {
    let context = ahead_of_origin();

    let pushed = push_closed_by(&context, "close_repo");

    assert_eq!(pushed, Ok(json!("something")));
}

#[test]
fn a_pull_that_lands_after_its_repository_closed_answers_that_it_landed() {
    let context = behind_origin();

    let pulled = closed_while_running(&context, "git_pull", "post-merge", "close_repo");

    assert_eq!(
        pulled,
        Ok(json!({ "outcome": { "kind": "landed" }, "safety_copy": null, "fetched": null }))
    );
    assert_eq!(
        std::fs::read_to_string(context.repo_path().join("b.txt")).unwrap(),
        "two"
    );
}

#[test]
fn a_pull_with_an_unknown_strategy_is_refused_before_it_runs() {
    let context = behind_origin();
    let before = context.repo().head().unwrap().target();
    let host = boot(WatcherState::disabled());
    let caller = host.caller();
    invoke(caller, "open_repo", json!({ "path": context.path() })).expect("open the repository");

    let pulled = invoke(
        caller,
        "git_pull",
        json!({ "path": context.path(), "strategy": "octopus" }),
    );

    assert!(pulled.is_err(), "the pull ran and answered {pulled:?}");
    assert_eq!(context.repo().head().unwrap().target(), before);
}

#[test]
fn a_fetch_that_lands_after_its_repository_closed_answers_that_it_landed() {
    let context = behind_origin();

    let fetched =
        closed_while_running(&context, "git_fetch", "reference-transaction", "close_repo");

    assert_eq!(fetched, Ok(Value::Null));
}

#[test]
fn force_closing_a_repository_stops_the_push_it_started() {
    let context = ahead_of_origin();
    let before = origin_main(&context);

    let pushed = push_closed_by(&context, "force_close_repo");

    assert_eq!(
        origin_main(&context),
        before,
        "the command answered {pushed:?}"
    );
    assert_eq!(pushed.unwrap_err()["code"], "cancelled");
}
