use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Condvar, Mutex};
use trunk_git::error::Code;

use serde_json::Value;

use super::connection::{Connection, rejection};
use super::notice::Tell;
use super::reach;
use super::reached::{Locked, Reached};
use super::{AssetRequest, Deadline, Name, Refused, Settings};

mod attempt;
mod remake;
mod route;

pub(super) use route::Route;

/// The machines this Trunk has reached, each with one connection. The commands share it
/// with the threads that read the connections.
pub(super) struct Connections {
    pub(super) settings: Option<Settings>,
    deadline: Deadline,
    pub(super) reached: Mutex<HashMap<String, Reached>>,
    /// Notified each time a try at connecting is over or has run out of grace,
    /// for whatever waited for it.
    tried: Condvar,
    /// How many tries at connecting began, which numbers the next one.
    tries: AtomicU64,
}

impl Connections {
    pub(super) fn new(settings: Option<Settings>, deadline: Deadline) -> Self {
        Self {
            settings,
            deadline,
            reached: Mutex::default(),
            tried: Condvar::new(),
            tries: AtomicU64::new(0),
        }
    }

    /// The connection a question about `machine` itself is sent on. A try at the
    /// machine that a request waits for is waited for first.
    pub(super) fn connection_to(
        self: &Arc<Self>,
        machine: &str,
        tell: &Tell,
    ) -> Result<Arc<Connection>, Refused> {
        self.connection_of(self.once_no_try_keeps_a_request(machine), machine, tell)
            .1
    }

    /// The connection `asset` is asked for on, or `not_open` when the window has not
    /// the repository it reads from open on its machine. A try at the machine is
    /// waited for first, and whether the repository is open is looked up and the
    /// connection made under the one hold of the lock that follows, so no close in
    /// between has a connection made for a repository that is open no longer.
    pub(super) fn connection_to_the_open_repository_of(
        self: &Arc<Self>,
        asset: &AssetRequest,
        tell: &Tell,
    ) -> Result<Arc<Connection>, Value> {
        let reached = self.once_no_try_keeps_a_request(&asset.machine);
        let is_open = reached
            .get(&asset.machine)
            .is_some_and(|known| known.open.holds(&asset.repo));
        if !is_open {
            let (machine, path) = (&asset.machine, &asset.repo);
            let name = Name { machine, path };
            return Err(rejection(
                Code::NotOpen,
                &format!("Repository not open: {name}"),
            ));
        }

        self.connected(reached, &asset.machine, tell).1
    }

    /// The lock on the machines, taken once no try at `machine` is under way that a
    /// request for it waits for.
    fn once_no_try_keeps_a_request(&self, machine: &str) -> Locked<'_> {
        self.tried
            .wait_while(self.reached.lock().unwrap(), |reached| {
                reached.get(machine).is_some_and(Reached::keeps_a_request)
            })
            .unwrap()
    }

    /// The connection of `machine`, made first when it has none or its last one
    /// ended, and the lock on the machines as it is held once that is known. The
    /// caller took it with `once_no_try_keeps_a_request` and holds it until it has
    /// kept what it needs, so no other request finds the connection before that. A
    /// machine with nothing open that no connection is made to is forgotten, since
    /// nothing is known of it that the next request needs.
    fn connected<'a>(
        self: &'a Arc<Self>,
        reached: Locked<'a>,
        machine: &str,
        tell: &Tell,
    ) -> (Locked<'a>, Result<Arc<Connection>, Value>) {
        let (reached, made) = self.connection_of(reached, machine, tell);

        (reached, made.map_err(|refused| refused.rejection(machine)))
    }

    /// The connection a request for `machine` is sent on, with why no connection could be had as the window tells
    /// one case from another.
    fn connection_of<'a>(
        self: &'a Arc<Self>,
        reached: Locked<'a>,
        machine: &str,
        tell: &Tell,
    ) -> (Locked<'a>, Result<Arc<Connection>, Refused>) {
        let (mut reached, made) = self.found_or_made(reached, machine, tell);
        if made.is_ok()
            && let Some(known) = reached.get_mut(machine)
        {
            known.unused = false;
        }

        (reached, made)
    }

    fn found_or_made<'a>(
        self: &'a Arc<Self>,
        mut reached: Locked<'a>,
        machine: &str,
        tell: &Tell,
    ) -> (Locked<'a>, Result<Arc<Connection>, Refused>) {
        let Some(settings) = &self.settings else {
            return (reached, Err(Refused::Unavailable));
        };

        let known = reached.entry(machine.to_owned()).or_default();
        if known.lost {
            return (reached, Err(Refused::Lost));
        }

        if let Some(connection) = known.connection() {
            return (reached, Ok(connection));
        }

        if known.ended_with_repositories_open() {
            return self.remade_apart(reached, settings, machine, tell);
        }

        let made;
        (reached, made) = self.attempt(reached, settings, machine, tell);
        let made = made.map_err(|unreachable| Refused::Unreached {
            reason: reach::unreached(&unreachable),
            why: unreachable.to_string(),
        });
        if made.is_err() {
            reached.remove(machine);
        }

        (reached, made)
    }
}
