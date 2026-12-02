//! `trunk serve`, the built binary, driven over its standard input and output as the
//! window on another machine will drive it. Every server runs under a home directory
//! and a store of its own: the test-built binary carries the shipped identifier, and
//! without them it would read the developer's real store.
#![cfg(unix)]

mod common;

use common::context::TestContext;
use common::hooks::PausedHook;
use common::serve::{Answer, HungLoginShell, ServeHarness, Server, Viewer};
use serde_json::{Value, json};
use trunk_lib::commands::registry;

fn harness() -> ServeHarness {
    ServeHarness::setup(env!("CARGO_BIN_EXE_trunk"))
}

fn repository() -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("first commit")
        .with_file("notes.md", "notes")
        .with_commit("second commit")
        .build()
}

fn strings<'a>(rows: &'a Value, field: &str) -> Vec<&'a str> {
    rows.as_array()
        .unwrap_or_else(|| panic!("no rows in {rows}"))
        .iter()
        .map(|row| row[field].as_str().unwrap())
        .collect()
}

fn refused(code: &str) -> Answer {
    Answer::Refused { code: code.into() }
}

#[test]
fn refuses_an_argument_after_serve_as_a_usage_error() {
    let output = harness().trunk(&["serve", "/some/repository"]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "usage: trunk serve\n"
    );
}

#[test]
fn writes_the_marker_then_its_first_message_after_whatever_was_written_before() {
    let harness = harness();

    let (_server, viewer) = harness.serve_after("Last login: Wed Dec  2\nno newline after this");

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

fn asset_url(repository: &TestContext, path: &str) -> String {
    tauri::Url::parse_with_params(
        "trunk-asset://asset/",
        [
            ("repo", repository.path()),
            ("rev", "working-tree"),
            ("path", path),
        ],
    )
    .unwrap()
    .into()
}

#[test]
fn answers_an_asset_request_with_the_files_bytes_and_its_type() {
    let image: &[u8] = b"\x89PNG\r\n\x1a\n\x00\xff{\"id\":1}\nnot a message\n";
    let repository = repository();
    std::fs::write(repository.repo_path().join("logo.png"), image).unwrap();
    let (_server, mut viewer) = harness().serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));

    let asked = viewer.send_asset(&asset_url(&repository, "logo.png"));
    let next = viewer.send("get_user_name", json!({ "path": repository.path() }));
    viewer.close();

    assert_eq!(
        viewer.answer(asked),
        Answer::Raw {
            mime: "image/png".into(),
            bytes: image.to_vec()
        }
    );
    assert!(matches!(viewer.answer(next), Answer::Ok(_)));
}

#[test]
fn pushes_repo_changed_when_a_file_is_written_in_the_working_tree() {
    let repository = repository();
    let (_server, mut viewer) = harness().serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));
    let watching = viewer.event("repo-changed");

    std::fs::write(repository.repo_path().join("written.txt"), "new").unwrap();
    let written = viewer.event("repo-changed");

    assert_eq!(
        [watching, written],
        [
            json!({ "repo": repository.path(), "paths": [] }),
            json!({ "repo": repository.path(), "paths": ["written.txt"] })
        ]
    );
}

/// A server that was asked for a commit a `pre-commit` hook is now holding.
struct HeldCommit {
    hook: PausedHook,
    server: Server,
    viewer: Viewer,
    commit: u64,
}

fn hold_a_commit(repository: &TestContext) -> HeldCommit {
    let hook = PausedHook::install(repository, "pre-commit");
    std::fs::write(repository.repo_path().join("staged.txt"), "staged").unwrap();
    let (server, mut viewer) = harness().serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));
    viewer.call(
        "stage_file",
        json!({ "path": repository.path(), "filePath": "staged.txt" }),
    );

    let commit = viewer.send(
        "create_commit",
        json!({ "path": repository.path(), "subject": "held by a hook" }),
    );
    hook.wait_until_started();

    HeldCommit {
        hook,
        server,
        viewer,
        commit,
    }
}

fn only_events(messages: &[Value]) -> Vec<Value> {
    let events = messages.iter().filter(|m| m.get("event").is_some());
    events.cloned().collect()
}

fn head_summary(repository: &TestContext) -> String {
    let repo = repository.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    head.summary().unwrap().unwrap().to_owned()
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
fn finishes_a_commit_a_hook_holds_when_its_input_closes_then_ends() {
    let repository = repository();
    let mut held = hold_a_commit(&repository);

    held.viewer.close();
    held.hook.let_go();
    let committed = held.viewer.answer(held.commit);
    let to_the_end_of_output = held.viewer.rest();
    let status = held.server.exit();

    assert_eq!(committed, Answer::Ok(Value::Null));
    assert_eq!(only_events(&to_the_end_of_output), to_the_end_of_output);
    assert_eq!(status.code(), Some(0));
    assert_eq!(head_summary(&repository), "held by a hook");
    assert!(!held.server.left_a_process_running());
}

fn told_to_terminate(repository: &TestContext) -> HeldCommit {
    let mut held = hold_a_commit(repository);
    held.server.terminate();
    held.viewer.send_until_refused(
        "ending",
        "get_user_name",
        &json!({ "path": repository.path() }),
    );
    held
}

#[test]
fn finishes_a_commit_a_hook_holds_when_it_is_told_to_terminate_then_ends() {
    let repository = repository();
    let mut held = told_to_terminate(&repository);

    held.hook.let_go();
    let committed = held.viewer.answer(held.commit);
    let to_the_end_of_output = held.viewer.rest();
    let status = held.server.exit();

    assert_eq!(committed, Answer::Ok(Value::Null));
    assert_eq!(only_events(&to_the_end_of_output), to_the_end_of_output);
    assert_eq!(status.code(), Some(0));
    assert_eq!(head_summary(&repository), "held by a hook");
    assert!(!held.server.left_a_process_running());
}

#[test]
fn exits_at_once_when_it_is_told_to_terminate_a_second_time() {
    let repository = repository();
    let mut held = told_to_terminate(&repository);

    held.server.terminate();
    let status = held.server.exit();

    held.hook.let_go_if_still_running();
    assert_eq!(status.code(), Some(1));
}

#[test]
fn leaves_no_login_shell_behind_when_it_ends_while_one_is_still_starting() {
    let repository = repository();
    let shell = HungLoginShell::install();
    let (mut server, mut viewer) = harness().with_login_shell(&shell.path()).serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));
    shell.wait_until_started();

    viewer.close();
    let status = server.exit();

    shell.wait_until_gone();
    assert_eq!(status.code(), Some(0));
}
