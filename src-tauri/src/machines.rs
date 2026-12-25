//! Repositories on other machines.
//!
//! A repository command whose path names one is answered by the Trunk on that
//! machine, in a session this Trunk opens through Tailscale Serve there on the first
//! such command and keeps for the ones that follow
//! (`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`,
//! `docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`).

mod answer;
mod asset_request;
mod connection;
mod connections;
mod deadline;
mod folder;
mod macs;
mod name;
mod notice;
mod open_repositories;
mod question;
mod reach;
mod reached;
mod recent;
mod reconnect;
mod refused;
mod request;
mod window;

use std::sync::{Arc, mpsc};

use serde_json::Value;

use connections::{Connections, Route};
use notice::Tell;

use crate::event::Event;

pub use asset_request::AssetRequest;
pub use deadline::{Cut, Deadline, GiveUp, Listened, OutOfGrace};
pub(crate) use deadline::{Heard, Timed};
pub(crate) use folder::*;
pub(crate) use macs::*;
pub(crate) use name::Name;
pub use notice::Notice;
pub use question::Question;
pub use reach::{Settings, Unreached};
pub(crate) use recent::*;
pub(crate) use reconnect::*;
pub use refused::Refused;
pub use request::{REPOSITORY_ARGUMENTS, Request};
pub(crate) use window::{asset, forward};

pub(crate) const MACHINE_CONNECTION_CHANGED: Event<notice::Link> =
    Event::named("machine-connection-changed");

/// What a command answered on another machine: its value, or what it rejected with.
pub type Answer = Result<Value, Value>;

/// The machines this Trunk has reached, each with one connection.
pub struct Machines {
    connections: Arc<Connections>,
}

impl Machines {
    /// The machines `settings` reaches, with each try at connecting to one given
    /// up when `deadline` says it has had its time.
    #[must_use]
    pub fn new(settings: Option<Settings>, deadline: Deadline) -> Self {
        Self {
            connections: Arc::new(Connections::new(settings, deadline)),
        }
    }

    /// Ask `question`, and hand `answered` what comes back. It connects as `send`
    /// does, and the connection it makes keeps no repository open.
    ///
    /// # Errors
    ///
    /// Returns why it was not sent: this Trunk reaches no machine, the window was
    /// told the machine is not connected, or it could not be reached.
    ///
    /// # Panics
    ///
    /// Panics when a lock on the connections is poisoned.
    pub fn ask(
        &self,
        question: Question<'_>,
        tell: impl Fn(Notice) + Send + Sync + 'static,
        answered: impl FnOnce(Answer) + Send + 'static,
    ) -> Result<(), Refused> {
        let tell = Tell::new(tell);
        let connection = self.connections.connection_to(question.machine, &tell);

        connection?.send(question.command, question.arguments, Box::new(answered));
        Ok(())
    }

    /// The Tailscale client these machines are reached through, `None` when there is
    /// none.
    #[must_use]
    pub(crate) fn tailscale(&self) -> Option<crate::tailscale::Tailscale> {
        Settings::tailscale(self.connections.settings.as_ref()).cloned()
    }

    /// Send `request` to its machine and hand `answered` what comes back. The first
    /// request for a machine waits for a connection to it, and a request made
    /// while another tries to connect to its machine waits for that try and is sent
    /// on the connection it makes. No request waits for a try at another machine.
    /// A connection this makes hands `tell` each change its server reports in a
    /// repository the window has open there, named as the window names it, and each
    /// write of the review store its server reports.
    ///
    /// A connection that ends with repositories open is made again at once, with no
    /// request, or for the request that finds it ended first. The one that replaces
    /// it hands `tell` a notice for each repository it opened again. A request for
    /// the machine waits for that try, the one that found the connection ended
    /// included, for no longer than the grace of a try. When the try outlasts its
    /// grace, or no connection can be made, `tell` is told the machine is not
    /// connected, and from then on a request for it is rejected where it is made,
    /// the ones that waited too, a try under way or not, until a server there
    /// answers a try, which `tell` is told as the machine being connected. Once a
    /// try has failed only `reconnect` makes another. A request that closes a
    /// repository there is answered where it is made instead, and once the window
    /// has none open there `tell` is told so and the next request connects as a
    /// first one does. A request that closes a repository the window has not open
    /// on its machine is answered where it is made too, connected or not, and
    /// makes no connection.
    ///
    /// # Panics
    ///
    /// Panics when a lock on the connections is poisoned.
    pub fn send(
        &self,
        request: Request,
        tell: impl Fn(Notice) + Send + Sync + 'static,
        answered: impl FnOnce(Answer) + Send + 'static,
    ) {
        let tell = Tell::new(tell);

        match self.connections.route(&request, &tell) {
            Ok(Route::There(connection, open)) => {
                connection.send_if(
                    &request.command,
                    &request.arguments,
                    Box::new(answered),
                    || open.keep(&request),
                );
            }
            Ok(Route::Here) => answered(Ok(Value::Null)),
            Err(refusal) => answered(Err(refusal)),
        }
    }

    /// The bytes `asset` asks its machine for, once they have all arrived, with the
    /// type to serve them as. It asks only for a file in a repository the window has
    /// open there, as a file here is read only from an open repository: an image a
    /// Markdown file names is an address its author chose, and no such address may
    /// start a connection to a machine the user never opened. Whether the
    /// repository is open is looked up once no try at the machine is under way that
    /// a request waits for. For that repository it then makes a connection as
    /// `send` does, and tells `tell` the same.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when the window has no such repository open, and what a
    /// command is rejected with when the machine cannot be reached, when its server
    /// cannot read the file, and when the connection ends first.
    ///
    /// # Panics
    ///
    /// Panics when a lock on the connections is poisoned.
    pub fn asset(
        &self,
        asset: &AssetRequest,
        tell: impl Fn(Notice) + Send + Sync + 'static,
    ) -> Result<(Vec<u8>, &'static str), Value> {
        let tell = Tell::new(tell);
        let connection = self
            .connections
            .connection_to_the_open_repository_of(asset, &tell)?;
        let (answered, arrived) = mpsc::channel();
        connection.request_asset(
            &asset.url,
            Box::new(move |bytes| {
                let _ = answered.send(bytes);
            }),
        );
        let bytes = arrived
            .recv()
            .expect("a connection answers or rejects every request")?;

        Ok((bytes, asset.mime))
    }

    /// Try once more to connect to `machine`, which `tell` was told is not
    /// connected, and hand `tell` how that went: the notices of a new connection and
    /// that the machine is connected, or that it still is not, with why this try
    /// failed. It waits for the connection, until the try is given up at the latest.
    /// When a try at the machine is under way already, that one is the try asked for:
    /// this returns at once, and how the try goes is told to whatever began it. Any
    /// other machine is left as it is.
    ///
    /// # Panics
    ///
    /// Panics when a lock on the connections is poisoned.
    pub fn reconnect(&self, machine: &str, tell: impl Fn(Notice) + Send + Sync + 'static) {
        self.connections.reconnect(machine, &Tell::new(tell));
    }
}

#[cfg(test)]
mod tests;
