use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, mpsc};

use serde_json::{Map, Value};

use super::Name;
use super::connection::Connection;
use super::request::{HIDES, OPENS, PATH, Request};
use crate::watcher::RepoChanged;

/// The repositories the window has open on one machine, as paths there, each with
/// what the window hid in it. The thread that reads a connection looks one up for
/// each change its server reports, so it has a lock of its own, which nothing holds
/// while it waits for a server.
#[derive(Clone, Default)]
pub(super) struct OpenRepositories(Arc<Mutex<BTreeMap<String, Hidden>>>);

/// The arguments of the last command that hid refs in a repository. `None` while the
/// window has sent none since it opened it.
pub(super) type Hidden = Option<Map<String, Value>>;

impl OpenRepositories {
    pub(super) fn holds(&self, path: &str) -> bool {
        self.0.lock().unwrap().contains_key(path)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.lock().unwrap().is_empty()
    }

    pub(super) fn all(&self) -> BTreeMap<String, Hidden> {
        self.0.lock().unwrap().clone()
    }

    /// Keep what `request` tells its server that the server replacing it has to be told
    /// again. A server keeps the refs hidden in a repository it is asked to open twice,
    /// and forgets them when it closes it. A close of a repository that is not open
    /// needs no command sent.
    pub(super) fn keep(&self, request: &Request) -> bool {
        let mut open = self.0.lock().unwrap();
        let path = request.path();

        if request.command == OPENS {
            open.entry(path.into()).or_default();
        }
        if request.command == HIDES
            && let Some(hidden) = open.get_mut(path)
        {
            *hidden = Some(request.arguments.clone());
        }
        if request.closes() {
            return open.remove(path).is_some();
        }

        true
    }

    /// `change` with its repository named the way the window names it on `machine`.
    /// `None` for a change in a repository the window has not open there, which no tab
    /// is waiting to hear.
    pub(super) fn as_the_window_names_it(
        &self,
        machine: &str,
        change: RepoChanged,
    ) -> Option<RepoChanged> {
        if !self.holds(change.repo.as_str()) {
            return None;
        }

        let repo = Name {
            machine,
            path: change.repo.as_str(),
        }
        .to_string()
        .into();
        Some(RepoChanged { repo, ..change })
    }
}

/// Open the repository at `path` on a new connection, then hide in it the refs
/// `hidden` names. A repository that no longer opens is left to the command that
/// needed it, which fails saying so.
pub(super) fn reopen(connection: &Connection, path: &str, hidden: Hidden) {
    ask(
        connection,
        OPENS,
        Map::from_iter([(PATH.into(), path.into())]),
    );
    if let Some(arguments) = hidden {
        ask(connection, HIDES, arguments);
    }
}

/// Send `command` and wait for its answer, whatever it is: a server runs its commands
/// at once, so one sent before the answer could find this one not yet done.
fn ask(connection: &Connection, command: &str, arguments: Map<String, Value>) {
    let (answered, answers) = mpsc::channel();

    connection.send(
        command,
        arguments,
        Box::new(move |answer| {
            let _ = answered.send(answer);
        }),
    );

    let _ = answers.recv();
}

#[cfg(test)]
mod tests;
