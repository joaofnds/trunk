//! Repositories on other machines.
//!
//! A repository command whose path names one is answered by the `trunk serve` on
//! that machine, which this Trunk starts over the user's `ssh` on the first such
//! command and keeps for the ones that follow
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).

mod connection;
mod name;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};
use tauri::ipc::{InvokeBody, InvokeResolver};
use tauri::{AppHandle, Manager, Runtime};

use connection::{Connection, rejection};
use name::Name;

/// The argument that names the repository a command acts on.
const PATH: &str = "path";

/// What a command answered on another machine: its value, or what it rejected with.
pub type Answer = Result<Value, Value>;

/// A repository command for another machine, with its path as that machine knows it.
#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    machine: String,
    command: String,
    arguments: Map<String, Value>,
}

impl Request {
    /// The request `command` makes when its path names a repository on another
    /// machine. `None` when it names one on this machine.
    #[must_use]
    pub fn of(command: &str, payload: &InvokeBody) -> Option<Self> {
        let InvokeBody::Json(Value::Object(arguments)) = payload else {
            return None;
        };
        let name = Name::parse(arguments.get(PATH)?.as_str()?)?;
        let mut arguments = arguments.clone();
        arguments.insert(PATH.into(), name.path.into());

        Some(Self {
            machine: name.machine.into(),
            command: command.into(),
            arguments,
        })
    }
}

/// The two programs that reach another machine.
pub struct Settings {
    /// What is run as `ssh`.
    ssh: String,
    /// The Trunk on the other machine, as a path there.
    server: String,
}

impl Settings {
    /// The programs `variable` names, `TRUNK_SSH` and `TRUNK_SERVER_BINARY`. `None`
    /// unless it names both, and a Trunk without them reaches no machine.
    pub fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Option<Self> {
        Some(Self {
            ssh: variable("TRUNK_SSH")?,
            server: variable("TRUNK_SERVER_BINARY")?,
        })
    }
}

/// The connections this Trunk holds, one for each machine it has reached.
pub struct Machines {
    settings: Option<Settings>,
    connections: Mutex<HashMap<String, Arc<Connection>>>,
}

impl Machines {
    #[must_use]
    pub fn new(settings: Option<Settings>) -> Self {
        Self {
            settings,
            connections: Mutex::default(),
        }
    }

    /// Send `request` to its machine and hand `answered` what comes back. The first
    /// request for a machine waits for `ssh` to connect to it.
    ///
    /// # Panics
    ///
    /// Panics when a lock on the connections is poisoned.
    pub fn send(&self, request: Request, answered: impl FnOnce(Answer) + Send + 'static) {
        match self.connection(&request.machine) {
            Ok(connection) => {
                connection.send(&request.command, request.arguments, Box::new(answered));
            }
            Err(refusal) => answered(Err(refusal)),
        }
    }

    fn connection(&self, machine: &str) -> Result<Arc<Connection>, Value> {
        let Some(settings) = &self.settings else {
            return Err(rejection(
                "machines_unavailable",
                "This Trunk does not open repositories on other machines yet.",
            ));
        };
        let mut connections = self.connections.lock().unwrap();
        if let Some(connection) = connections.get(machine) {
            return Ok(Arc::clone(connection));
        }

        let connection = Connection::start(settings, machine).map_err(|error| {
            rejection(
                "machine_unreachable",
                &format!("Could not connect to {machine}: {error}"),
            )
        })?;
        let connection = Arc::new(connection);
        connections.insert(machine.into(), Arc::clone(&connection));
        drop(connections);

        Ok(connection)
    }
}

/// Answer `resolver` with what `request` answers on its machine. It runs on the
/// blocking pool, so the thread that delivered the command never waits for `ssh`.
pub fn forward<R: Runtime>(app: AppHandle<R>, request: Request, resolver: InvokeResolver<R>) {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Machines>()
            .send(request, move |answer| match answer {
                Ok(value) => resolver.resolve(value),
                Err(error) => resolver.reject(error),
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn request(arguments: Value) -> Option<Request> {
        Request::of("get_status", &InvokeBody::Json(arguments))
    }

    #[test]
    fn a_command_for_another_machine_carries_the_path_on_that_machine() {
        let request = request(json!({ "path": "ssh://delta/Users/ada/trunk", "limit": 5 }));

        assert_eq!(
            request,
            Some(Request {
                machine: "delta".into(),
                command: "get_status".into(),
                arguments: json!({ "path": "/Users/ada/trunk", "limit": 5 })
                    .as_object()
                    .unwrap()
                    .clone(),
            })
        );
    }

    #[test]
    fn a_command_for_a_path_on_this_machine_is_no_request() {
        assert_eq!(request(json!({ "path": "/Users/ada/trunk" })), None);
    }

    #[test]
    fn a_trunk_given_no_ssh_program_reaches_no_machine() {
        let only_the_server = |variable: &str| (variable != "TRUNK_SSH").then(|| "trunk".into());
        let machines = Machines::new(Settings::from_environment(only_the_server));
        let (answered, answers) = std::sync::mpsc::channel();

        machines.send(
            request(json!({ "path": "ssh://delta/Users/ada/trunk" })).unwrap(),
            move |answer| answered.send(answer).unwrap(),
        );

        assert_eq!(
            answers.recv().unwrap(),
            Err(rejection(
                "machines_unavailable",
                "This Trunk does not open repositories on other machines yet."
            ))
        );
    }
}
