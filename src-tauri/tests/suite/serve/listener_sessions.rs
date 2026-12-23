use serde_json::Value;
use serde_json::json;

use crate::common::context::TestContext;
use crate::common::serve::answer::Answer;
use crate::serve::fixtures::answers::neither_events_nor_beats;
use crate::serve::fixtures::answers::refused;
use crate::serve::fixtures::answers::strings;
use crate::serve::fixtures::held_commit::commit_held_by_a_hook;
use crate::serve::fixtures::server::OWNER;
use crate::serve::fixtures::server::harness;
use crate::serve::fixtures::server::repository;

fn a_repository_with_a_branch() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "a")
        .with_commit("on main")
        .with_branch("topic")
        .checkout("topic")
        .with_file("b.txt", "b")
        .with_commit("on topic")
        .checkout("main")
        .build()
}

#[test]
fn a_listener_told_to_end_says_so_in_its_last_exit() {
    let harness = harness();
    let mut listening = harness.listen();

    listening.server.terminate();

    assert!(listening.server.exit().success());
    assert_eq!(harness.last_exit().as_deref(), Some("ended when told to"));
}

#[test]
fn a_listener_told_to_terminate_while_it_admits_a_connection_starts_no_session_for_it() {
    let repository = repository();
    let mut listening = harness().listen();
    let mut viewer = listening.upgrade(OWNER).unwrap();
    let (hook, commit) = commit_held_by_a_hook(&mut viewer, &repository);
    listening.tailscale.hold();
    let admitting = listening.upgrade_waiting(OWNER);
    listening.tailscale.wait_until_asked();

    listening.server.terminate();
    viewer.send_until_refused(
        "ending",
        "get_user_name",
        &json!({ "path": repository.path() }),
    );
    listening.tailscale.let_go();
    let latecomer = admitting.answered();
    hook.let_go();
    let committed = viewer.answer(commit);
    let status = listening.server.exit();

    assert_eq!(latecomer.err(), Some(503));
    assert_eq!(committed, Answer::Ok(Value::Null));
    assert!(status.success());
    assert_eq!(listening.sessions(1).len(), 1);
    assert!(!listening.server.left_a_process_running());
}

#[test]
fn a_listener_outlives_a_connection_and_ends_only_that_ones_session() {
    let repository = repository();
    let mut listening = harness().listen();
    let mut first = listening.upgrade(OWNER).unwrap();
    let mut second = listening.upgrade(OWNER).unwrap();
    let sessions = listening.sessions(2);

    first.close();
    listening.ended(sessions[0]);
    second.call("open_repo", json!({ "path": repository.path() }));
    let mut third = listening.upgrade(OWNER).unwrap();
    third.call("open_repo", json!({ "path": repository.path() }));

    assert_eq!(neither_events_nor_beats(&first.rest()), Vec::<Value>::new());
}

#[test]
fn a_listener_refuses_a_line_over_the_size_it_stated_and_answers_the_next_request() {
    let repository = repository();
    let listening = harness().listen();
    let mut viewer = listening.upgrade(OWNER).unwrap();
    let limit = usize::try_from(viewer.hello()["maxRequestBytes"].as_u64().unwrap()).unwrap();

    viewer.write_line(&"x".repeat(limit + 1));
    let next = viewer.send("open_repo", json!({ "path": repository.path() }));

    assert_eq!(viewer.refusal_without_id(), refused("oversized"));
    assert_eq!(viewer.answer(next), Answer::Ok(Value::Null));
}

#[test]
fn refs_one_connection_hides_stay_in_the_graph_of_another() {
    let repository = a_repository_with_a_branch();
    let listening = harness().listen();
    let mut hiding = listening.upgrade(OWNER).unwrap();
    let mut showing = listening.upgrade(OWNER).unwrap();
    let opened = json!({ "path": repository.path() });
    hiding.call("open_repo", opened.clone());
    showing.call("open_repo", opened);

    let hidden = hiding.call(
        "set_ref_visibility",
        json!({
            "path": repository.path(),
            "visibility": { "hiddenRefs": ["refs/heads/topic"] },
            "loaded": 0,
        }),
    );
    let graph = showing.call(
        "get_commit_graph",
        json!({ "path": repository.path(), "offset": 0 }),
    );

    assert_eq!(strings(&hidden["commits"], "summary"), ["on main"]);
    assert_eq!(
        strings(&graph["commits"], "summary"),
        ["on topic", "on main"]
    );
}

#[test]
fn a_listener_told_to_terminate_ends_each_session_and_exits() {
    let mut listening = harness().listen();
    let _viewer = listening.upgrade(OWNER).unwrap();
    let sessions = listening.sessions(1);

    listening.server.terminate();
    listening.ended(sessions[0]);
    let status = listening.server.exit();

    assert!(status.success());
    assert!(!listening.server.left_a_process_running());
}
