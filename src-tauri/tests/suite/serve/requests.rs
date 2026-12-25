use serde_json::Value;
use serde_json::json;
use trunk_git::test_repo::RemoteCommit;
use trunk_lib::commands::registry;
use trunk_lib::watcher::RepoChanged;

use crate::common::context::TestContext;
use crate::common::hooks::RecordingMergeDriver;
use crate::common::serve::answer::Answer;
use crate::serve::fixtures::answers::refused;
use crate::serve::fixtures::answers::strings;
use crate::serve::fixtures::held_commit::hold_a_commit;
use crate::serve::fixtures::server::harness;
use crate::serve::fixtures::server::repository;

/// A repository whose pull has to merge `a.txt`, which it merges through the
/// `recorded` merge driver.
fn diverged_from_origin() -> TestContext {
    TestContext::builder()
        .with_file(".gitattributes", "a.txt merge=recorded\n")
        .with_file("a.txt", "one\ntwo\nthree\n")
        .with_commit("base")
        .with_remote("origin")
        .with_pushed("origin", "main")
        .with_tracking("origin", "main")
        .with_remote_commit(RemoteCommit {
            remote: "origin".into(),
            branch: "main".into(),
            path: "a.txt".into(),
            content: "zero\none\ntwo\nthree\n".into(),
            message: "upstream adds zero".into(),
        })
        .with_file("a.txt", "one\ntwo\nthree\nfour\n")
        .with_commit("local adds four")
        .build()
}

fn ids_answered_ok(messages: &[Value]) -> Vec<u64> {
    let answered = messages.iter().filter(|m| m.get("ok").is_some());
    let mut ids: Vec<u64> = answered.filter_map(|m| m["id"].as_u64()).collect();
    ids.sort_unstable();
    ids
}

#[test]
fn refuses_an_argument_after_serve_as_a_usage_error() {
    let output = harness().trunk(&["serve", "/some/repository"]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "usage: trunk serve [--port <port>]\n"
    );
}

#[test]
fn writes_its_first_message_before_anything_else() {
    let harness = harness();

    let (_server, viewer) = harness.serve();

    assert_eq!(
        viewer.hello(),
        &json!({
            "trunk": env!("CARGO_PKG_VERSION"),
            "home": harness.home(),
            "maxInFlight": 64,
            "maxRequestBytes": 33_554_432,
            "beatMs": 5000,
            "silenceMs": 15000,
        })
    );
}

#[test]
fn opens_a_repository_and_reads_its_graph_and_its_status() {
    let repository = repository();
    std::fs::write(repository.repo_path().join("untracked.txt"), "new").unwrap();
    let (_server, mut viewer) = harness().serve();

    viewer.call("open_repo", json!({ "path": repository.path() }));
    let graph = viewer.call(
        "get_commit_graph",
        json!({ "path": repository.path(), "offset": 0 }),
    );
    let status = viewer.call("get_status", json!({ "path": repository.path() }));

    assert_eq!(
        strings(&graph["commits"], "summary"),
        ["second commit", "first commit"]
    );
    assert_eq!(strings(&status["unstaged"], "path"), ["untracked.txt"]);
}

#[test]
fn refuses_every_app_command_and_answers_the_next_request() {
    let repository = repository();
    let (_server, mut viewer) = harness().serve();

    let not_refused: Vec<&str> = registry::app::NAMES
        .iter()
        .copied()
        .filter(|name| {
            let request = viewer.send(name, json!({}));
            viewer.answer(request) != refused("unknown_command")
        })
        .collect();
    let opened = viewer.call("open_repo", json!({ "path": repository.path() }));

    assert_eq!(not_refused, Vec::<&str>::new());
    assert_eq!(opened, Value::Null);
}

#[test]
fn refuses_a_line_that_is_not_json_and_answers_the_next_request() {
    let repository = repository();
    let (_server, mut viewer) = harness().serve();

    viewer.write_line("open the repository, please");
    let next = viewer.send("open_repo", json!({ "path": repository.path() }));
    viewer.close();

    assert_eq!(viewer.refusal_without_id(), refused("malformed"));
    assert_eq!(viewer.answer(next), Answer::Ok(Value::Null));
}

#[test]
fn refuses_a_line_that_is_no_request_by_its_id_and_answers_the_next_request() {
    let repository = repository();
    let (_server, mut viewer) = harness().serve();

    viewer.write_line(r#"{"id":41,"command":"open_repo"}"#);
    let next = viewer.send("open_repo", json!({ "path": repository.path() }));
    viewer.close();

    assert_eq!(viewer.answer(41), refused("malformed"));
    assert_eq!(viewer.answer(next), Answer::Ok(Value::Null));
}

#[test]
fn refuses_a_line_over_the_size_it_stated_and_answers_the_next_request() {
    let repository = repository();
    let (_server, mut viewer) = harness().serve();
    let limit = usize::try_from(viewer.hello()["maxRequestBytes"].as_u64().unwrap()).unwrap();

    viewer.write_line(&"x".repeat(limit + 1));
    let next = viewer.send("open_repo", json!({ "path": repository.path() }));
    viewer.close();

    assert_eq!(viewer.refusal_without_id(), refused("oversized"));
    assert_eq!(viewer.answer(next), Answer::Ok(Value::Null));
}

#[test]
fn pushes_repo_changed_when_a_file_is_written_in_the_working_tree() {
    let repository = repository();
    let (_server, mut viewer) = harness().serve();
    trunk_watch::settled::file_events_settled();
    viewer.call("open_repo", json!({ "path": repository.path() }));
    let watching = viewer.event("repo-changed");

    std::fs::write(repository.repo_path().join("written.txt"), "new").unwrap();
    let written = viewer.event("repo-changed");

    let changes: [RepoChanged; 2] =
        [watching, written].map(|change| serde_json::from_value(change).unwrap());
    assert_eq!(
        changes,
        [
            RepoChanged::whole_repo(repository.path().clone()),
            RepoChanged {
                paths: vec!["written.txt".to_owned()],
                ..RepoChanged::whole_repo(repository.path().clone())
            }
        ]
    );
}

#[test]
fn answers_a_later_request_while_a_hook_holds_an_earlier_one() {
    let repository = repository();
    let mut held = hold_a_commit(&repository);

    let later = held
        .viewer
        .call("get_user_name", json!({ "path": repository.path() }));
    held.hook.let_go();
    let committed = held.viewer.answer(held.commit);

    assert_eq!(later, json!("Test User"));
    assert_eq!(committed, Answer::Ok(Value::Null));
}

#[test]
fn gives_a_merge_driver_a_pull_starts_nothing_to_read_and_answers_every_request_sent_meanwhile() {
    let repository = diverged_from_origin();
    let driver = RecordingMergeDriver::install(&repository, "recorded");
    let (_server, mut viewer) = harness().serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));

    let pull = viewer.send("git_pull", json!({ "path": repository.path() }));
    driver.wait_until_started();
    let mut asked = vec![pull];
    for _request in 0..8 {
        asked.push(viewer.send("get_user_name", json!({ "path": repository.path() })));
    }
    viewer.close();
    let to_the_end_of_output = viewer.rest();

    assert_eq!(
        driver.record(),
        "standard input is /dev/null and one read returned []"
    );
    assert_eq!(ids_answered_ok(&to_the_end_of_output), asked);
}
