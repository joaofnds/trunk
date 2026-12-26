use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, mpsc};

use serde_json::{Map, Value};

use super::Name;
use super::connection::Connection;
use super::request::{HIDES, OPENS, PATH, Request};
use crate::repo_changed::RepoChanged;

/// The thread that reads a connection looks a repository up for each change its server
/// reports, so this has a lock of its own, which nothing holds while it waits for a server.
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

    /// A server keeps the refs hidden in a repository it is asked to open twice, and
    /// forgets them when it closes it. A close of a repository that is not open needs no
    /// command sent.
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

/// A repository that no longer opens is left to the command that needed it, which fails
/// saying so.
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

/// A server runs its commands at once, so one sent before the answer could find this one
/// not yet done.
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
