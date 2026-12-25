use std::sync::Mutex;
use trunk_git::error::Code;

use serde_json::{Map, json};
use tauri::ipc::InvokeBody;

use super::connection::{Connection, rejection};
use super::reached::Reached;
use super::refused::not_connected;
use super::*;

/// `command` for `/repository` on `delta`.
fn request(command: &str) -> Request {
    let arguments = json!({ "path": "tailnet://delta/repository" });

    Request::of(command, &InvokeBody::Json(arguments)).unwrap()
}

/// Why a connection to a machine that does not answer was not made.
const NEVER_ANSWERED: &str = "the connection ended before its server answered";

/// `delta` while it does not answer. Each connection to it is a script that adds
/// a line to `tries` and ends.
struct DeltaNotAnswering {
    machines: Machines,
    tries: std::path::PathBuf,
    told: Arc<Mutex<Vec<Value>>>,
    _directory: tempfile::TempDir,
}

impl DeltaNotAnswering {
    /// With `/repository` open on it, between the end of its connection and
    /// what is done about that.
    fn just_ended() -> Self {
        let delta = Self::never_reached();
        let ended = Reached {
            last_connection: Some(Arc::new(Connection::ended())),
            ..Reached::default()
        };
        ended.open.keep(&request("open_repo"));
        delta
            .machines
            .connections
            .reached
            .lock()
            .unwrap()
            .insert("delta".into(), ended);

        delta
    }

    fn never_reached() -> Self {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::TempDir::new().unwrap();
        let tries = directory.path().join("tries");
        let script = directory.path().join("delta");
        std::fs::write(
            &script,
            format!("#!/bin/sh\necho tried >>'{}'\nexit 1\n", tries.display()),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let settings = Settings::program(script);

        Self {
            machines: Machines::new(Some(settings), Deadline::told_by(drop)),
            tries,
            told: Arc::default(),
            _directory: directory,
        }
    }

    fn telling(&self) -> impl Fn(Notice) + Send + Sync + 'static {
        let told = Arc::clone(&self.told);

        move |notice| {
            let carried = match notice {
                Notice::Repository(change) => serde_json::to_value(change).unwrap(),
                Notice::Reviews => Value::Null,
                Notice::Machine(link) => serde_json::to_value(link).unwrap(),
            };
            told.lock().unwrap().push(carried);
        }
    }

    /// What `command` answers for `/repository`.
    fn answer(&self, command: &str) -> Answer {
        let (answered, answers) = mpsc::channel();

        self.machines
            .send(request(command), self.telling(), move |answer| {
                answered.send(answer).unwrap();
            });

        answers.recv().unwrap()
    }

    /// The thread that read the connection gets to what it does at its end.
    fn its_end_is_acted_on(&self) {
        let tell = Tell::new(self.telling());
        self.machines.connections.replace("delta", &tell);
    }

    fn told(&self) -> Vec<Value> {
        self.told.lock().unwrap().clone()
    }

    fn tries(&self) -> usize {
        std::fs::read_to_string(&self.tries)
            .unwrap_or_default()
            .lines()
            .count()
    }
}

fn told_not_connected() -> Value {
    json!({ "machine": "delta", "connected": false, "reason": NEVER_ANSWERED, "needs_a_change": false })
}

#[test]
#[cfg(unix)]
fn a_command_made_before_its_ended_connection_is_acted_on_is_rejected_as_not_connected() {
    let delta = DeltaNotAnswering::just_ended();

    let answer = delta.answer("get_status");

    assert_eq!(answer, Err(not_connected("delta")));
    assert_eq!(delta.told(), [told_not_connected()]);
}

#[test]
#[cfg(unix)]
fn a_connection_a_command_found_ended_is_tried_once_for_both() {
    let delta = DeltaNotAnswering::just_ended();
    delta.answer("get_status").unwrap_err();

    delta.its_end_is_acted_on();

    assert_eq!(delta.tries(), 1);
    assert_eq!(delta.told(), [told_not_connected()]);
}

#[test]
#[cfg(unix)]
fn a_repository_closed_before_its_ended_connection_is_acted_on_is_closed() {
    let delta = DeltaNotAnswering::just_ended();

    let answer = delta.answer("close_repo");

    assert_eq!(answer, Ok(Value::Null));
    assert_eq!(
        delta.told(),
        [
            told_not_connected(),
            json!({ "machine": "delta", "connected": true, "reason": null, "needs_a_change": false })
        ]
    );
}

#[test]
#[cfg(unix)]
fn a_machine_whose_first_try_fails_is_not_kept() {
    let delta = DeltaNotAnswering::never_reached();

    delta.answer("get_status").unwrap_err();

    assert!(
        delta
            .machines
            .connections
            .reached
            .lock()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_trunk_on_a_machine_without_tailscale_reaches_no_machine() {
    let machines = Machines::new(
        Settings::from_environment(|_| None, |_| false),
        Deadline::told_by(drop),
    );
    let (answered, answers) = mpsc::channel();

    machines.send(
        request("get_status"),
        |_| {},
        move |answer| answered.send(answer).unwrap(),
    );

    assert_eq!(
        answers.recv().unwrap(),
        Err(rejection(
            Code::MachinesUnavailable,
            "Tailscale is not installed on this machine, so Trunk reaches no other machine."
        ))
    );
}

#[test]
fn a_question_on_a_machine_without_tailscale_is_refused_as_unavailable() {
    let machines = Machines::new(
        Settings::from_environment(|_| None, |_| false),
        Deadline::told_by(drop),
    );

    let asked = machines.ask(
        Question {
            machine: "delta",
            command: "recent_repositories",
            arguments: Map::new(),
        },
        |_| {},
        |_| {},
    );

    assert_eq!(asked, Err(Refused::Unavailable));
}
