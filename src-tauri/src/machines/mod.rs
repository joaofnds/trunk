//! Repositories on other machines.
//!
//! A repository command whose path names one is answered by the `trunk serve` on
//! that machine, which this Trunk starts over the user's `ssh` on the first such
//! command and keeps for the ones that follow
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).

mod connection;
mod name;

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, mpsc};

use serde_json::{Map, Value};
use tauri::ipc::{InvokeBody, InvokeResolver};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::watcher::RepoChanged;
use connection::{Connection, rejection};
use name::Name;

/// The argument that names the repository a command acts on.
const PATH: &str = "path";

/// Every argument of a repository command that names a repository, as the window
/// writes it. A redo names the one its undo ran in beside the one it acts on.
pub const REPOSITORY_ARGUMENTS: [&str; 2] = [PATH, "expectedRepoPath"];

/// The command that opens a repository on the machine that serves it.
const OPENS: &str = "open_repo";

/// The commands that close one there.
const CLOSES: [&str; 2] = ["close_repo", "force_close_repo"];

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
    /// machine, with each argument that names that repository carrying its path
    /// there. `None` when the path names a repository on this machine.
    #[must_use]
    pub fn of(command: &str, payload: &InvokeBody) -> Option<Self> {
        let InvokeBody::Json(Value::Object(arguments)) = payload else {
            return None;
        };
        let named = arguments.get(PATH)?.as_str()?;
        let name = Name::parse(named)?;
        let mut arguments = arguments.clone();
        for argument in REPOSITORY_ARGUMENTS {
            if arguments.get(argument).and_then(Value::as_str) == Some(named) {
                arguments.insert(argument.into(), name.path.into());
            }
        }

        Some(Self {
            machine: name.machine.into(),
            command: command.into(),
            arguments,
        })
    }

    /// The repository it acts on, as a path on its machine.
    fn path(&self) -> &str {
        self.arguments[PATH]
            .as_str()
            .expect("a request is made with its path")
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

/// The machines this Trunk has reached, each with one connection.
pub struct Machines {
    settings: Option<Settings>,
    reached: Mutex<HashMap<String, Reached>>,
}

/// A machine's connection, and the repositories the window has opened there. A
/// server holds a repository only once it was asked to open it, so the connection
/// that replaces one that ended opens them again.
struct Reached {
    connection: Arc<Connection>,
    open: Open,
}

/// The repositories the window has open on one machine, as paths there. The thread
/// that reads a connection looks one up for each change its server reports, so it
/// has a lock of its own, which nothing holds while it waits for a server.
type Open = Arc<Mutex<BTreeSet<String>>>;

impl Machines {
    #[must_use]
    pub fn new(settings: Option<Settings>) -> Self {
        Self {
            settings,
            reached: Mutex::default(),
        }
    }

    /// Send `request` to its machine and hand `answered` what comes back. The first
    /// request for a machine waits for `ssh` to connect to it, and so does the first
    /// after its connection ended. A connection this makes hands `changed` each
    /// change its server reports in a repository the window has open there, named
    /// as the window names it.
    ///
    /// # Panics
    ///
    /// Panics when a lock on the connections is poisoned.
    pub fn send(
        &self,
        request: Request,
        changed: impl Fn(RepoChanged) + Send + 'static,
        answered: impl FnOnce(Answer) + Send + 'static,
    ) {
        match self.connection(&request, changed) {
            Ok(connection) => {
                connection.send(&request.command, request.arguments, Box::new(answered));
            }
            Err(refusal) => answered(Err(refusal)),
        }
    }

    fn connection(
        &self,
        request: &Request,
        changed: impl Fn(RepoChanged) + Send + 'static,
    ) -> Result<Arc<Connection>, Value> {
        let Some(settings) = &self.settings else {
            return Err(rejection(
                "machines_unavailable",
                "This Trunk does not open repositories on other machines yet.",
            ));
        };
        let machine = &request.machine;
        let mut reached = self.reached.lock().unwrap();
        if reached
            .get(machine)
            .is_none_or(|known| known.connection.has_ended())
        {
            let open = reached
                .get(machine)
                .map(|known| Arc::clone(&known.open))
                .unwrap_or_default();
            let named = machine.clone();
            let watched = Arc::clone(&open);
            let connection = Connection::start(settings, machine, move |change| {
                if let Some(change) = as_the_window_names_it(&named, &watched, change) {
                    changed(change);
                }
            })
            .map_err(|error| {
                rejection(
                    "machine_unreachable",
                    &format!("Could not connect to {machine}: {error}"),
                )
            })?;
            let opened = open.lock().unwrap().clone();
            for path in &opened {
                reopen(&connection, path);
            }
            reached.insert(
                machine.clone(),
                Reached {
                    connection: Arc::new(connection),
                    open,
                },
            );
        }

        let known = &reached[machine];
        if request.command == OPENS {
            known.open.lock().unwrap().insert(request.path().into());
        }
        if CLOSES.contains(&request.command.as_str()) {
            known.open.lock().unwrap().remove(request.path());
        }
        let connection = Arc::clone(&known.connection);
        drop(reached);

        Ok(connection)
    }
}

/// `change` with its repository named the way the window names it on `machine`.
/// `None` for a change in a repository the window has not open there, which no tab
/// is waiting to hear.
fn as_the_window_names_it(machine: &str, open: &Open, change: RepoChanged) -> Option<RepoChanged> {
    if !open.lock().unwrap().contains(&change.repo) {
        return None;
    }

    let repo = Name {
        machine,
        path: &change.repo,
    }
    .to_string();
    Some(RepoChanged { repo, ..change })
}

/// Open the repository at `path` on a new connection, and wait for the answer: a
/// server runs its commands at once, so one sent before the answer could find the
/// repository not yet open. A repository that no longer opens is left to the command
/// that needed it, which fails saying so.
fn reopen(connection: &Connection, path: &str) {
    let arguments = Map::from_iter([(PATH.into(), path.into())]);
    let (answered, answers) = mpsc::channel();

    connection.send(
        OPENS,
        arguments,
        Box::new(move |answer| {
            let _ = answered.send(answer);
        }),
    );

    let _ = answers.recv();
}

/// Answer `resolver` with what `request` answers on its machine. It runs on the
/// blocking pool, so the thread that delivered the command never waits for `ssh`.
///
/// A change the machine reports in a repository the window has open there is emitted
/// as this Trunk's own `repo-changed`, so the tab hears it as it hears a change here.
pub fn forward<R: Runtime>(app: AppHandle<R>, request: Request, resolver: InvokeResolver<R>) {
    tauri::async_runtime::spawn_blocking(move || {
        let window = app.clone();

        app.state::<Machines>().send(
            request,
            move |change| {
                let _ = window.emit("repo-changed", change);
            },
            move |answer| match answer {
                Ok(value) => resolver.resolve(value),
                Err(error) => resolver.reject(error),
            },
        );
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

    fn redo(expected: &str) -> Request {
        let arguments = json!({
            "path": "ssh://delta/Users/ada/trunk",
            "expectedRepoPath": expected,
        });

        Request::of("redo_commit", &InvokeBody::Json(arguments)).unwrap()
    }

    #[test]
    fn a_redo_for_the_repository_its_undo_ran_in_expects_the_path_on_that_machine() {
        let request = redo("ssh://delta/Users/ada/trunk");

        assert_eq!(request.arguments["expectedRepoPath"], "/Users/ada/trunk");
    }

    #[test]
    fn a_redo_whose_undo_ran_on_a_third_machine_still_expects_that_one() {
        let request = redo("ssh://gamma/Users/ada/trunk");

        assert_eq!(
            request.arguments["expectedRepoPath"],
            "ssh://gamma/Users/ada/trunk"
        );
    }

    fn open(paths: &[&str]) -> Open {
        let paths = paths.iter().map(|path| (*path).to_owned()).collect();

        Arc::new(Mutex::new(paths))
    }

    #[test]
    fn a_change_in_an_open_repository_names_it_as_the_window_does() {
        let open = open(&["/Users/ada/trunk"]);
        let reported = RepoChanged {
            paths: vec!["a.txt".into()],
            ..RepoChanged::whole_repo("/Users/ada/trunk")
        };

        let relayed = as_the_window_names_it("delta", &open, reported.clone());

        assert_eq!(
            relayed,
            Some(RepoChanged {
                repo: "ssh://delta/Users/ada/trunk".into(),
                ..reported
            })
        );
    }

    #[test]
    fn a_change_in_a_repository_the_window_has_not_open_there_is_dropped() {
        let open = open(&["/Users/ada/trunk"]);
        let reported = RepoChanged::whole_repo("/Users/ada/other");

        assert_eq!(as_the_window_names_it("delta", &open, reported), None);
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
            |_| {},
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
