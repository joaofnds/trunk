use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::json;

use super::remotes::RemoteFixture;

/// What a worker says when its input ends after the request, as it does once the app that
/// started it is gone.
pub(crate) fn left_alone_after_its_request(fixture: &RemoteFixture, arguments: &[&str]) -> String {
    let request = json!({
        "path": fixture.path(),
        "remote": "origin",
        "append_fetch_head": false,
    });
    let mut worker = Command::new(env!("CARGO_BIN_EXE_trunk"))
        .args(arguments)
        .env(
            trunk_lib::fetch_worker::RESOLVED_PATH_VARIABLE,
            "/usr/bin:/bin",
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(worker.stdin.take().unwrap(), "{request}").unwrap();

    let ended = worker.wait_with_output().unwrap();

    String::from_utf8(ended.stdout).unwrap()
}
