//! `trunk serve`, the built binary, driven over its standard input and output as the
//! window on another machine will drive it. Every server runs under a home directory
//! and a store of its own: the test-built binary carries the shipped identifier, and
//! without them it would read the developer's real store.
#![cfg(unix)]

mod common;

use common::context::TestContext;
use common::serve::{Answer, ServeHarness};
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
