//! What the viewing side sends a machine across the life and death of its connections.
//! The `ssh` here is a script that plays a server. One writes down each line it reads
//! and answers every command with nothing, except the one that makes it hang up. The
//! other keeps its answer until it has heard a beat.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::ipc::InvokeBody;
use tempfile::TempDir;
use trunk_git::error::TrunkError;
use trunk_lib::machines::{Answer, Machines, Request, Settings};

/// The command the script answers by ending the connection.
const HANGS_UP: &str = "hang_up";

/// Far longer than any answer takes, so that a command nothing answers fails its test
/// in place of hanging it.
const DEADLINE: Duration = Duration::from_mins(1);

/// A machine named `delta` whose every connection is the script, and what the
/// script was sent.
struct Delta {
    machines: Machines,
    heard: PathBuf,
    told: Arc<Mutex<Vec<Value>>>,
    _directory: TempDir,
}

impl Delta {
    fn reachable() -> Self {
        Self::served_by(server_script)
    }

    fn answering_only_after_a_beat() -> Self {
        Self::served_by(|_| BEAT_FIRST_SCRIPT.into())
    }

    fn served_by(script: impl Fn(&std::path::Path) -> String) -> Self {
        let directory = TempDir::new().unwrap();
        let heard = directory.path().join("heard");
        let ssh = directory.path().join("ssh");
        std::fs::write(&ssh, script(&heard)).unwrap();
        std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let settings = Settings::from_environment(|variable| match variable {
            "TRUNK_SSH" => Some(ssh.to_str().unwrap().into()),
            "TRUNK_SERVER_BINARY" => Some("trunk".into()),
            _ => None,
        });

        Self {
            machines: Machines::new(settings),
            heard,
            told: Arc::default(),
            _directory: directory,
        }
    }

    /// What `command` answers for the repository at `path` on the machine.
    fn answer(&self, command: &str, path: &str) -> Answer {
        self.answer_to(command, json!({ "path": format!("ssh://delta{path}") }))
    }

    /// What hiding the ref `hidden` answers for the repository at `path` there.
    fn hide(&self, path: &str, hidden: &str) -> Answer {
        let arguments = json!({
            "path": format!("ssh://delta{path}"),
            "visibility": { "hiddenRefs": [hidden], "hiddenStashes": [] },
            "loaded": 200,
        });

        self.answer_to("set_ref_visibility", arguments)
    }

    fn answer_to(&self, command: &str, arguments: Value) -> Answer {
        let request = Request::of(command, &InvokeBody::Json(arguments)).unwrap();
        let (answered, answers) = mpsc::channel();

        let told = Arc::clone(&self.told);
        self.machines.send(
            request,
            move |notice| {
                let notice = serde_json::to_value(notice).unwrap();
                told.lock().unwrap().push(notice);
            },
            move |answer| answered.send(answer).unwrap(),
        );

        answers
            .recv_timeout(DEADLINE)
            .expect("the command is answered")
    }

    /// What the window was told about the machine's repositories, as it reads it.
    fn told(&self) -> Vec<Value> {
        self.told.lock().unwrap().clone()
    }

    /// Each connection made and each command sent, oldest first.
    fn heard(&self) -> Vec<String> {
        std::fs::read_to_string(&self.heard)
            .unwrap()
            .lines()
            .map(|line| {
                serde_json::from_str::<Value>(line).map_or_else(|_| line.into(), |sent| said(&sent))
            })
            .collect()
    }
}

/// A command as these tests name it: what it is, the repository it acts on, and the
/// refs it hides when it hides any.
fn said(sent: &Value) -> String {
    let command = format!(
        "{} {}",
        sent["cmd"].as_str().unwrap(),
        sent["args"]["path"].as_str().unwrap()
    );
    let Some(hidden) = sent["args"]["visibility"]["hiddenRefs"].as_array() else {
        return command;
    };

    let hidden: Vec<&str> = hidden.iter().filter_map(Value::as_str).collect();
    format!("{command} hiding {}", hidden.join(" "))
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

/// A server that keeps the answer to a command until it has heard a beat. Its first
/// message names a beat every millisecond.
const BEAT_FIRST_SCRIPT: &str = r#"#!/bin/sh
printf '\n__TRUNK_SERVE__\n{"beatMs":1}\n'
owed=
while read -r line; do
	case "$line" in
	*'"beat"'*)
		if [ -n "$owed" ]; then
			printf '{"id":%s,"ok":null}\n' "$owed"
			owed=
		fi
		;;
	*) owed=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p') ;;
	esac
done
"#;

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

#[test]
fn a_new_connection_tells_the_window_the_server_of_each_repository_it_opened_was_replaced() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.told(),
        [json!({ "repo": "ssh://delta/repository", "paths": [], "server_replaced": true })]
    );
}

#[test]
fn a_new_connection_hides_the_refs_the_window_hid_before_it_answers() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard().split_off(4),
        [
            "connected",
            "open_repo /repository",
            "set_ref_visibility /repository hiding refs/heads/topic",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_new_connection_hides_only_what_the_window_hid_last() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta.hide("/repository", "refs/heads/other").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard().split_off(6),
        [
            "open_repo /repository",
            "set_ref_visibility /repository hiding refs/heads/other",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_repository_the_window_opens_again_keeps_the_refs_it_hid() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard().split_off(6),
        [
            "open_repo /repository",
            "set_ref_visibility /repository hiding refs/heads/topic",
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

#[test]
fn a_new_connection_leaves_a_repository_closed_before_its_refs_were_hidden_unopened() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer("close_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta.answer(HANGS_UP, "/other").unwrap_err();

    delta.answer("get_status", "/other").unwrap();

    assert_eq!(delta.heard().split_off(6), ["get_status /other"]);
}

#[test]
fn a_connection_is_sent_beats_at_the_pace_its_servers_first_message_names() {
    let delta = Delta::answering_only_after_a_beat();

    let answer = delta.answer("get_status", "/repository");

    assert_eq!(answer, Ok(Value::Null));
}
