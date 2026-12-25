use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::background_fetch::fixtures::remotes::RemoteFixture;
use crate::background_fetch::fixtures::worker_process::left_alone_after_its_request;

#[test]
fn a_worker_given_the_apps_path_never_starts_the_login_shell() {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().unwrap();
    let started = directory.path().join("started");
    let shell = directory.path().join("shell.sh");
    std::fs::write(
        &shell,
        format!("#!/bin/sh\n: > '{}'\nexec sleep 86400\n", started.display()),
    )
    .unwrap();
    std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o700)).unwrap();

    let answered = Command::new(env!("CARGO_BIN_EXE_trunk"))
        .arg("--background-fetch-worker")
        .env("SHELL", &shell)
        .env(
            trunk_lib::fetch_worker::RESOLVED_PATH_VARIABLE,
            "/usr/bin:/bin",
        )
        .stdin(Stdio::null())
        .output()
        .unwrap();

    assert!(answered.status.success());
    assert!(!started.exists(), "the worker started the login shell");
}

#[test]
fn a_worker_whose_app_is_gone_moves_no_branch() {
    let fixture = RemoteFixture::new();
    fixture.advance_main();

    let said = left_alone_after_its_request(
        &fixture,
        &["--background-fetch-worker", "--ask-before-writing"],
    );

    assert!(said.starts_with("asks to write\n"), "{said}");
    assert_eq!(fixture.seen_main(), Some(fixture.root));
}

#[test]
fn a_worker_an_older_app_starts_moves_the_branch_and_says_only_its_result() {
    let fixture = RemoteFixture::new();
    let advanced = fixture.advance_main();

    let said = left_alone_after_its_request(&fixture, &["--background-fetch-worker"]);

    let result: Value = serde_json::from_str(&said).unwrap();
    assert_eq!(result, json!({ "error": null, "metadata_written": true }));
    assert_eq!(fixture.seen_main(), Some(advanced));
}
