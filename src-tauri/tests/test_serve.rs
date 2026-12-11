//! `trunk serve`, the built binary, driven over its standard input and output as the
//! window on another machine will drive it. Every server runs under a home directory
//! and a store of its own: the test-built binary carries the shipped identifier, and
//! without them it would read the developer's real store.
#![cfg(unix)]

mod common;

use common::context::TestContext;
use common::hooks::{PausedHook, RecordingMergeDriver};
use common::serve::{
    Answer, Deadlines, HungLoginShell, Login, ServeHarness, Server, Viewer, through_serve,
};
use serde_json::{Value, json};
use std::io::Read;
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

/// The code of a failure, which a command rejects with as a string holding JSON.
fn failure_code(answer: Answer) -> String {
    let Answer::Err(Value::String(failure)) = answer else {
        panic!("not a failure as a command rejects with one: {answer:?}");
    };
    let failure: Value = serde_json::from_str(&failure).unwrap();
    failure["code"].as_str().unwrap().to_owned()
}

#[test]
fn answers_an_asset_request_that_fails_as_a_command_that_fails_the_same_way() {
    let never_opened = repository();
    let (_server, mut viewer) = harness().serve();

    let asset = viewer.send_asset(&asset_url(&never_opened, "logo.png"));
    let command = viewer.send("get_status", json!({ "path": never_opened.path() }));
    let failures = [viewer.answer(asset), viewer.answer(command)];

    assert_eq!(failures.map(failure_code), ["not_open", "not_open"]);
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
    let (server, mut viewer) = harness().serve();
    let (hook, commit) = commit_held_by_a_hook(&mut viewer, repository);

    HeldCommit {
        hook,
        server,
        viewer,
        commit,
    }
}

/// Ask `viewer` for a commit in `repository` that a `pre-commit` hook holds until it
/// is let go, and return the hook and the commit's request.
fn commit_held_by_a_hook(viewer: &mut Viewer, repository: &TestContext) -> (PausedHook, u64) {
    let hook = PausedHook::install(repository, "pre-commit");
    std::fs::write(repository.repo_path().join("staged.txt"), "staged").unwrap();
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

    (hook, commit)
}

fn neither_events_nor_beats(messages: &[Value]) -> Vec<Value> {
    let said_to_a_request = messages
        .iter()
        .filter(|m| m.get("event").is_none() && m.get("beat").is_none());
    said_to_a_request.cloned().collect()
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
    assert_eq!(
        neither_events_nor_beats(&to_the_end_of_output),
        Vec::<Value>::new()
    );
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
    assert_eq!(
        neither_events_nor_beats(&to_the_end_of_output),
        Vec::<Value>::new()
    );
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
        .with_remote_commit(
            "origin",
            "main",
            "a.txt",
            "zero\none\ntwo\nthree\n",
            "upstream adds zero",
        )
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

fn head(repository: &TestContext) -> String {
    let repo = repository.repo();
    repo.head().unwrap().target().unwrap().to_string()
}

/// Comment on the first line of `notes.md` in the commit that added it, and send it.
fn comment(viewer: &mut Viewer, repository: &TestContext, text: &str) {
    let anchor = json!({
        "commit_oid": head(repository),
        "file_path": "notes.md",
        "source": "Diff",
        "side": "New",
        "start_line": 1,
        "end_line": 1,
    });
    viewer.call(
        "add_thread",
        json!({
            "path": repository.path(),
            "text": text,
            "anchor": anchor,
            "cachedExcerpt": "notes",
            "delivery": "send",
            "wholeFile": false,
        }),
    );
}

fn stdout(output: &std::process::Output) -> String {
    assert!(output.status.success(), "trunk failed: {output:?}");
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn trunk_review_on_the_same_machine_lists_a_comment_written_through_it() {
    let repository = repository();
    let harness = harness();
    let (_server, mut viewer) = harness.serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));

    comment(
        &mut viewer,
        &repository,
        "why notes and not a README section?",
    );
    let threads = viewer.call("list_threads", json!({ "path": repository.path() }));
    let review = threads[0]["review_id"].as_str().unwrap();
    let listed = stdout(&harness.trunk_review(repository.repo_path(), &["threads", review]));

    assert_eq!(
        strings(&threads, "text"),
        ["why notes and not a README section?"]
    );
    assert!(
        listed.contains("why notes and not a README section?"),
        "trunk review threads printed: {listed}"
    );
}

/// The id of a comment sent through a server that has since ended.
fn a_sent_comment(harness: &ServeHarness, repository: &TestContext) -> String {
    let (mut server, mut viewer) = harness.serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));
    comment(
        &mut viewer,
        repository,
        "why notes and not a README section?",
    );
    let threads = viewer.call("list_threads", json!({ "path": repository.path() }));
    viewer.close();
    server.exit();

    threads[0]["id"].as_str().unwrap().to_owned()
}

#[test]
fn pushes_reviews_changed_when_trunk_review_replies_and_then_lists_the_reply() {
    let repository = repository();
    let harness = harness();
    let thread = a_sent_comment(&harness, &repository);
    let (_server, mut viewer) = harness.serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));

    let replied = harness.trunk_review(
        repository.repo_path(),
        &["reply", &thread, "the README is for users"],
    );
    let pushed = viewer.event("reviews-changed");
    let threads = viewer.call("list_threads", json!({ "path": repository.path() }));

    assert!(replied.status.success(), "trunk review reply: {replied:?}");
    assert_eq!(pushed, Value::Null);
    assert_eq!(
        strings(&threads[0]["replies"], "text"),
        ["the README is for users"]
    );
}

fn files_named(name: &str, under: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(under).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_named(name, &path));
        } else if path.file_name().is_some_and(|file| file == name) {
            found.push(path);
        }
    }
    found
}

#[test]
fn keeps_its_store_under_the_home_directory_where_trunk_review_reads_it() {
    let repository = repository();
    let harness = harness().with_the_store_under_home();
    let (_server, mut viewer) = harness.serve();
    viewer.call("open_repo", json!({ "path": repository.path() }));

    comment(&mut viewer, &repository, "kept under the home directory");
    let threads = viewer.call("list_threads", json!({ "path": repository.path() }));
    let review = threads[0]["review_id"].as_str().unwrap();
    let listed = stdout(&harness.trunk_review(repository.repo_path(), &["threads", review]));

    assert_eq!(files_named("reviews.db", harness.home()).len(), 1);
    assert!(
        listed.contains("kept under the home directory"),
        "trunk review threads printed: {listed}"
    );
}

fn sorted_texts(threads: &Value) -> Vec<&str> {
    let mut texts = strings(threads, "text");
    texts.sort_unstable();
    texts
}

#[test]
fn two_servers_on_one_store_each_list_a_comment_written_through_the_other() {
    let repository = repository();
    let harness = harness().with_the_store_under_home();
    let (_first_server, mut first) = harness.serve();
    let (_second_server, mut second) = harness.serve();
    first.call("open_repo", json!({ "path": repository.path() }));
    second.call("open_repo", json!({ "path": repository.path() }));

    comment(&mut first, &repository, "written through the first");
    let listed_by_second = second.call("list_threads", json!({ "path": repository.path() }));
    comment(&mut second, &repository, "written through the second");
    let listed_by_first = first.call("list_threads", json!({ "path": repository.path() }));

    assert_eq!(
        sorted_texts(&listed_by_second),
        ["written through the first"]
    );
    assert_eq!(
        sorted_texts(&listed_by_first),
        ["written through the first", "written through the second"]
    );
}

/// The login delta is signed in to Tailscale with, which `DELTA_STATUS` names.
const OWNER: Login = Some("ada@example.com");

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
fn a_listener_serves_a_session_to_an_upgrade_from_its_own_login() {
    let repository = repository();
    let listening = harness().listen();

    let mut viewer = listening.upgrade(OWNER).unwrap();
    viewer.call("open_repo", json!({ "path": repository.path() }));
    let graph = viewer.call(
        "get_commit_graph",
        json!({ "path": repository.path(), "offset": 0 }),
    );

    assert_eq!(viewer.hello()["trunk"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        strings(&graph["commits"], "summary"),
        ["second commit", "first commit"]
    );
}

#[test]
fn a_listener_refuses_an_upgrade_that_did_not_come_through_serve_before_it_asks_tailscale() {
    let mut listening = harness().listen();

    let refused = listening.upgrade_not_through_serve(OWNER);

    assert_eq!(refused.err(), Some(404));
    assert_eq!(listening.said(), Vec::<String>::new());
    assert_eq!(listening.tailscale.times_asked(), 0);
}

#[test]
fn a_listener_that_finds_no_secret_lets_nobody_in() {
    let mut listening = harness().with_no_secret().listen();

    let refused = listening.upgrade(OWNER);

    assert_eq!(refused.err(), Some(404));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_refuses_an_upgrade_from_another_login_and_starts_nothing() {
    let mut listening = harness().listen();

    let refused = listening.upgrade(Some("eve@example.com"));

    assert_eq!(refused.err(), Some(403));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_refuses_an_upgrade_with_no_login_as_from_a_tagged_device() {
    let mut listening = harness().listen();

    let refused = listening.upgrade(None);

    assert_eq!(refused.err(), Some(403));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_refuses_an_upgrade_a_web_page_made_from_its_own_logins_device_and_starts_nothing() {
    let mut listening = harness().listen();

    let refused = listening.upgrade_from_a_web_page(OWNER, "https://evil.example");

    assert_eq!(refused.err(), Some(403));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_refuses_a_plain_request_and_a_preflight_from_its_own_login() {
    let mut listening = harness().listen();
    let from_the_owner =
        "Host: delta.tail1234.ts.net:47801\r\nTailscale-User-Login: ada@example.com\r\n";

    let root = through_serve("/");

    let plain = listening.request(&format!("GET {root} HTTP/1.1\r\n{from_the_owner}\r\n"));
    let preflight = listening.request(&format!(
        "OPTIONS {root} HTTP/1.1\r\n{from_the_owner}Origin: https://example.com\r\nAccess-Control-Request-Method: GET\r\n\r\n"
    ));

    assert_eq!((plain, preflight), (400, 400));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_whose_tailscale_fails_refuses_an_upgrade_as_unable_to_say_who_may_come_in() {
    let mut listening = harness().listen();
    listening.tailscale.fail();

    let refused = listening.upgrade(OWNER);

    assert_eq!(refused.err(), Some(503));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_keeps_why_its_tailscale_failed_with_the_refusal_in_its_refusal_log() {
    let harness = harness();
    let listening = harness.listen();
    listening.tailscale.fail();

    let refused = listening.upgrade(OWNER);

    assert_eq!(refused.err(), Some(503));
    assert_eq!(
        harness.refusals(),
        vec![
            "refused a connection, as Tailscale on this machine could not say how it stands: \
             Tailscale on this machine failed: exit status: 1"
                .to_owned(),
        ]
    );
}

#[test]
fn a_listener_whose_tailscale_does_not_answer_in_time_refuses_an_upgrade() {
    let mut listening = harness().listen_with(Deadlines::Told);
    listening.tailscale.hold();
    let upgrading = listening.upgrade_waiting(OWNER);
    listening.tailscale.wait_until_asked();

    listening.passes("tailscale");

    assert_eq!(upgrading.answered().err(), Some(503));
}

#[test]
fn a_listener_that_cannot_read_the_accounts_refuses_the_owners_upgrade_and_starts_nothing() {
    let harness = harness();
    let mut listening = harness.listen();
    harness.accounts_cannot_be_read();

    let refused = listening.upgrade(OWNER).err();

    assert_eq!(refused, Some(503));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_keeps_why_it_could_not_read_the_accounts_with_the_refusal_in_its_refusal_log() {
    let harness = harness();
    let listening = harness.listen();
    harness.accounts_cannot_be_read();

    let refused = listening.upgrade(OWNER);

    assert_eq!(refused.err(), Some(503));
    assert_eq!(
        harness.refusals(),
        vec![
            "refused a connection, as this Mac's accounts could not be read: \
             No such file or directory (os error 2)"
                .to_owned()
        ]
    );
}

#[test]
fn a_listener_refuses_an_upgrade_with_no_login_before_it_asks_tailscale() {
    let listening = harness().listen();

    let refused = listening.upgrade(None);

    assert_eq!(refused.err(), Some(403));
    assert_eq!(listening.tailscale.times_asked(), 0);
}

#[test]
fn a_listener_refuses_an_upgrade_serve_forwarded_from_its_own_machine() {
    let mut listening = harness().listen();

    let refused = listening.upgrade_from_this_machine(OWNER);

    assert_eq!(refused.err(), Some(403));
    assert_eq!(listening.said(), Vec::<String>::new());
}

#[test]
fn a_listener_on_a_mac_with_another_account_a_person_signs_in_to_never_listens_and_says_why() {
    let harness = harness();

    let (status, said) = harness.listener_exit(&["ada", "eve"]);

    assert_eq!(
        status.code(),
        Some(0),
        "launchd starts no listener that ends on purpose"
    );
    assert!(!said.contains("listening on"), "{said}");
    let why = harness
        .last_exit()
        .expect("the listener says why it exited");
    assert!(why.contains("ada") && why.contains("eve"), "{why}");
}

#[test]
fn a_listener_on_a_mac_that_gains_an_account_a_person_signs_in_to_refuses_the_next_upgrade_and_ends()
 {
    let harness = harness();
    let mut listening = harness.listen();
    harness.accounts_are(&["ada", "eve"]);

    let refused = listening.upgrade(OWNER).err();
    let status = listening.server.exit();

    assert_eq!(refused, Some(503));
    assert_eq!(
        status.code(),
        Some(0),
        "launchd starts no listener that ends on purpose"
    );
    let why = harness
        .last_exit()
        .expect("the listener says why it exited");
    assert!(why.contains("ada") && why.contains("eve"), "{why}");
}

#[test]
fn a_listener_refuses_an_upgrade_from_another_login_before_it_counts_the_accounts() {
    let harness = harness();
    let listening = harness.listen();
    harness.accounts_are(&["ada", "eve"]);

    let refused = listening.upgrade(Some("eve@example.com")).err();

    assert_eq!(refused, Some(403));
}

#[test]
fn a_listener_whose_trunk_was_updated_refuses_a_request_without_the_secret_as_not_through_serve() {
    let harness = harness().with_a_trunk_of_its_own();
    let listening = harness.listen_with(Deadlines::Told);
    harness.update_trunk();

    let refused = listening.upgrade_not_through_serve(OWNER).err();

    assert_eq!(refused, Some(404));
}

#[test]
fn a_listener_whose_trunk_was_updated_refuses_an_upgrade_from_another_login_as_such() {
    let harness = harness().with_a_trunk_of_its_own();
    let listening = harness.listen_with(Deadlines::Told);
    harness.update_trunk();

    let refused = listening.upgrade(Some("eve@example.com")).err();

    assert_eq!(refused, Some(403));
}

#[test]
fn a_listener_running_as_many_sessions_as_it_may_turns_the_next_upgrade_away() {
    let listening = harness().with_sessions_at_once(1).listen();
    let _first = listening.upgrade(OWNER).unwrap();

    let refused = listening.upgrade(OWNER).err();

    assert_eq!(refused, Some(429));
}

#[test]
fn a_listener_lets_an_upgrade_in_once_a_session_it_had_no_room_for_ends() {
    let mut listening = harness().with_sessions_at_once(1).listen();
    let mut first = listening.upgrade(OWNER).unwrap();
    let sessions = listening.sessions(1);

    first.close();
    listening.ended(sessions[0]);

    listening
        .upgrade(OWNER)
        .expect("the listener has room again");
}

#[test]
fn a_listener_whose_trunk_was_updated_while_a_hook_holds_a_session_starts_again_once_its_wait_for_sessions_passes()
 {
    let repository = repository();
    let harness = harness().with_a_trunk_of_its_own();
    let mut listening = harness.listen_with(Deadlines::Told);
    let mut viewer = listening.upgrade(OWNER).unwrap();
    let (hook, _commit) = commit_held_by_a_hook(&mut viewer, &repository);
    harness.update_trunk();
    let refused = listening.upgrade(OWNER).err();

    listening.passes("sessions");
    listening.listening_again();
    hook.let_go();

    assert_eq!(refused, Some(503));
    listening
        .upgrade(OWNER)
        .expect("the new Trunk lets the owner in");
}

#[test]
fn a_listener_whose_trunk_was_updated_starts_again_only_once_its_sessions_have_ended() {
    let repository = repository();
    let harness = harness().with_a_trunk_of_its_own();
    let mut listening = harness.listen_with(Deadlines::Told);
    let mut viewer = listening.upgrade(OWNER).unwrap();
    let (hook, _commit) = commit_held_by_a_hook(&mut viewer, &repository);
    let session = listening.sessions(1)[0];
    harness.update_trunk();
    let refused = listening.upgrade(OWNER).err();

    hook.let_go();
    let said = listening.listening_again();

    let ended = format!("session {session} ended");
    assert_eq!(refused, Some(503));
    assert!(said.iter().any(|line| line.starts_with(&ended)), "{said:?}");
}

#[test]
fn a_listener_whose_trunk_was_updated_refuses_the_next_upgrade_and_starts_again_as_the_new_one() {
    let harness = harness().with_a_trunk_of_its_own();
    let mut listening = harness.listen_with(Deadlines::Told);
    harness.update_trunk();

    let refused = listening.upgrade(OWNER).err();
    listening.listening_again();
    let _viewer = listening
        .upgrade(OWNER)
        .expect("the new Trunk lets the owner in");
    let session = listening.sessions(1)[0];

    assert_eq!(refused, Some(503));
    assert!(
        listening.server.is_parent_of(session),
        "the process started is the one listening again"
    );
}

#[test]
fn a_listener_whose_trunk_was_updated_while_no_session_runs_starts_again_once_it_looks() {
    let harness = harness().with_a_trunk_of_its_own();
    let mut listening = harness.listen_with(Deadlines::Told);
    harness.update_trunk();

    listening.looks();
    listening.listening_again();

    listening
        .upgrade(OWNER)
        .expect("the new Trunk lets the owner in, with no refusal first");
}

#[test]
fn a_listener_whose_trunk_was_updated_while_a_session_runs_keeps_serving_it_once_it_looks() {
    let repository = repository();
    let harness = harness().with_a_trunk_of_its_own();
    let mut listening = harness.listen_with(Deadlines::Told);
    let mut viewer = listening.upgrade(OWNER).unwrap();
    harness.update_trunk();

    listening.looks();
    listening.says("updated, starts again once no viewer is served or let in");
    let opened = viewer.call("open_repo", json!({ "path": repository.path() }));

    assert_eq!(opened, Value::Null, "the session still answers");
}

#[test]
fn a_listener_whose_trunk_was_updated_while_a_session_ran_starts_again_once_it_looks_after_the_session_ends()
 {
    let harness = harness().with_a_trunk_of_its_own();
    let mut listening = harness.listen_with(Deadlines::Told);
    let mut viewer = listening.upgrade(OWNER).unwrap();
    let session = listening.sessions(1)[0];
    harness.update_trunk();
    listening.looks();
    listening.says("updated, starts again once no viewer is served or let in");
    viewer.close();
    listening.ended(session);

    listening.looks();
    listening.listening_again();

    listening
        .upgrade(OWNER)
        .expect("the new Trunk lets the owner in, with no refusal first");
}

#[test]
fn a_listener_whose_trunk_was_updated_while_it_checks_an_upgrade_answers_it_before_starting_again()
{
    let harness = harness().with_a_trunk_of_its_own();
    let mut listening = harness.listen_with(Deadlines::Told);
    listening.tailscale.hold();
    let upgrading = listening.upgrade_waiting(OWNER);
    listening.tailscale.wait_until_asked();
    harness.update_trunk();

    listening.looks();
    listening.says("updated, starts again once no viewer is served or let in");
    listening.tailscale.let_go();
    let refused = upgrading.answered().err();
    listening.listening_again();

    assert_eq!(refused, Some(503), "the viewer is told why, not cut off");
}

#[test]
fn a_listener_whose_trunk_was_not_updated_keeps_listening_once_it_looks() {
    let harness = harness().with_a_trunk_of_its_own();
    let mut listening = harness.listen_with(Deadlines::Told);

    listening.looks();

    listening
        .upgrade(OWNER)
        .expect("the listener lets the owner in where it listened");
}

#[test]
fn a_listener_whose_trunk_was_updated_while_a_session_runs_says_it_waits_once_however_often_it_looks()
 {
    let harness = harness().with_a_trunk_of_its_own();
    let mut listening = harness.listen_with(Deadlines::Told);
    let _viewer = listening.upgrade(OWNER).unwrap();
    harness.update_trunk();

    listening.looks();
    listening.looks();
    listening.looks();

    let waits = listening
        .said()
        .iter()
        .filter(|line| line.starts_with("updated, starts again"))
        .count();
    assert_eq!(waits, 1, "{:?}", listening.said());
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
fn a_listener_closes_a_connection_whose_request_has_not_arrived_when_its_deadline_passes() {
    let mut listening = harness().listen_with(Deadlines::Told);
    let mut silent = listening.connect_saying_nothing();

    listening.passes("head");

    assert_eq!(silent.read(&mut [0; 1]).unwrap(), 0);
}

#[test]
fn a_listener_turns_away_a_connection_while_as_many_as_it_admits_at_once_wait() {
    let mut listening = harness().listen();
    let _waiting: Vec<_> = (0..8).map(|_| listening.connect_saying_nothing()).collect();

    let mut turned_away = listening.connect_saying_nothing();
    listening.says("turned away a connection");

    assert_eq!(turned_away.read(&mut [0; 1]).unwrap(), 0);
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
