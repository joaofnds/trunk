//! What the viewing side sends a machine across the life and death of its connections.
//! The `ssh` here is a script that plays a server: it writes down each line it reads
//! and answers every command with nothing, except the one that makes it hang up.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::mpsc;

use serde_json::{Value, json};
use tauri::ipc::InvokeBody;
use tempfile::TempDir;
use trunk_git::error::TrunkError;
use trunk_lib::machines::{Answer, Machines, Request, Settings};

/// The command the script answers by ending the connection.
const HANGS_UP: &str = "hang_up";

/// A machine named `delta` whose every connection is the script, and what the
/// script was sent.
struct Delta {
    machines: Machines,
    heard: PathBuf,
    _directory: TempDir,
}

impl Delta {
    fn reachable() -> Self {
        let directory = TempDir::new().unwrap();
        let heard = directory.path().join("heard");
        let ssh = directory.path().join("ssh");
        std::fs::write(&ssh, server_script(&heard)).unwrap();
        std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let settings = Settings::from_environment(|variable| match variable {
            "TRUNK_SSH" => Some(ssh.to_str().unwrap().into()),
            "TRUNK_SERVER_BINARY" => Some("trunk".into()),
            _ => None,
        });

        Self {
            machines: Machines::new(settings),
            heard,
            _directory: directory,
        }
    }

    /// What `command` answers for the repository at `path` on the machine.
    fn answer(&self, command: &str, path: &str) -> Answer {
        let arguments = json!({ "path": format!("ssh://delta{path}") });
        let request = Request::of(command, &InvokeBody::Json(arguments)).unwrap();
        let (answered, answers) = mpsc::channel();

        self.machines
            .send(request, move |answer| answered.send(answer).unwrap());

        answers.recv().unwrap()
    }

    /// Each connection made and each command sent, oldest first.
    fn heard(&self) -> Vec<String> {
        std::fs::read_to_string(&self.heard)
            .unwrap()
            .lines()
            .map(|line| {
                serde_json::from_str::<Value>(line).map_or_else(
                    |_| line.into(),
                    |sent| {
                        format!(
                            "{} {}",
                            sent["cmd"].as_str().unwrap(),
                            sent["args"]["path"].as_str().unwrap()
                        )
                    },
                )
            })
            .collect()
    }
}

/// The first message names a beat so rare that none falls due inside a test.
fn server_script(heard: &std::path::Path) -> String {
    format!(
        r#"#!/bin/sh
heard='{heard}'
echo connected >>"$heard"
printf '\n__TRUNK_SERVE__\n{{"beatMs":3600000}}\n'
while read -r line; do
	printf '%s\n' "$line" >>"$heard"
	case "$line" in
	*'"{HANGS_UP}"'*) exit 0 ;;
	esac
	id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
	printf '{{"id":%s,"ok":null}}\n' "$id"
done
"#,
        heard = heard.display()
    )
}

fn connection_ended() -> Answer {
    Err(Value::String(
        TrunkError::new(
            "connection_ended",
            "The connection to delta ended before it answered.",
        )
        .to_json(),
    ))
}

#[test]
fn a_command_waiting_when_its_connection_ends_is_rejected_and_sent_once() {
    let delta = Delta::reachable();

    let waiting = delta.answer(HANGS_UP, "/repository");
    let next = delta.answer("get_status", "/repository");

    assert_eq!(waiting, connection_ended());
    assert_eq!(next, Ok(Value::Null));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "hang_up /repository",
            "connected",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_new_connection_opens_the_repository_the_window_has_open_before_it_answers() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "hang_up /repository",
            "connected",
            "open_repo /repository",
            "get_status /repository"
        ]
    );
}

/// What a second connection is sent after the window opened a repository and closed
/// it with `closes` on the first.
fn heard_after_closing_with(closes: &str) -> Vec<String> {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(closes, "/repository").unwrap();
    delta.answer(HANGS_UP, "/other").unwrap_err();

    delta.answer("get_status", "/other").unwrap();

    delta.heard().split_off(5)
}

#[test]
fn a_new_connection_leaves_a_repository_the_window_closed_unopened() {
    assert_eq!(
        heard_after_closing_with("close_repo"),
        ["get_status /other"]
    );
}

#[test]
fn a_new_connection_leaves_a_repository_the_window_force_closed_unopened() {
    assert_eq!(
        heard_after_closing_with("force_close_repo"),
        ["get_status /other"]
    );
}
