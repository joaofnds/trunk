mod answer;
mod asset_request;
mod connection;
mod connections;
mod deadline;
mod folder;
mod macs;
mod name;
mod not_answered;
mod notice;
mod open_repositories;
mod question;
mod reach;
mod reached;
mod recent;
mod refused;
mod request;
mod window;

use std::sync::{Arc, mpsc};

use serde_json::Value;

use connections::{Connections, Route};
use notice::Tell;

use crate::event::Event;

pub(crate) use answer::said;
pub use asset_request::AssetRequest;
pub use deadline::{Cut, Deadline, GiveUp, Listened, OutOfGrace};
pub(crate) use deadline::{Heard, Timed};
pub(crate) use folder::Folder;
pub(crate) use macs::Macs;
pub(crate) use name::Name;
pub use notice::Notice;
pub use question::Question;
pub use reach::{Failure, Settings, Unreached};
pub(crate) use recent::Recent;
pub use refused::Refused;
pub use request::Request;
pub(crate) use window::{asset, forward, reconnect};

pub(crate) const MACHINE_CONNECTION_CHANGED: Event<notice::MachineLink> =
    Event::named("machine-connection-changed");

/// Every command this Trunk names to send another machine, or to read what the window sends
/// one.
#[cfg(test)]
pub(crate) const NAMED_COMMANDS: [&str; 6] = [
    request::OPENS,
    request::HIDES,
    request::CLOSES[0],
    request::CLOSES[1],
    folder::LISTS_A_FOLDER,
    recent::LISTS_RECENT,
];

pub type Answer = Result<Value, Value>;

pub struct Machines {
    connections: Arc<Connections>,
}

impl Machines {
    #[must_use]
    pub fn new(settings: Option<Settings>, deadline: Deadline) -> Self {
        Self {
            connections: Arc::new(Connections::new(settings, deadline)),
        }
    }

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

    #[must_use]
    pub(crate) fn tailscale(&self) -> Option<crate::tailscale::Tailscale> {
        Settings::tailscale(self.connections.settings.as_ref()).cloned()
    }

    /// The first request for a machine waits for a connection to it, and one made during
    /// a try waits for that try. No request waits for a try at another machine.
    ///
    /// A connection that ends with repositories open is made again at once. When that try
    /// outlasts its grace or fails, `tell` is told the machine is not connected, and
    /// every request for it, the waiting ones included, is rejected until a server there
    /// answers. Once a try has failed only `reconnect` makes another.
    ///
    /// A repository the machine could not be reached to open is rejected with why, counts
    /// as open there from then on, and opens once a server there answers.
    ///
    /// A request that closes a repository is answered here while the machine is not
    /// connected, or where the window has it not open there, and makes no connection.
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

    /// Asks only for a file in a repository the window has open there.
    ///
    /// An image a Markdown file names is an address its author chose, and no such address
    /// may start a connection to a machine the user never opened.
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

    /// Tries a machine the window was told is not connected, and tells of any other that it
    /// is. Waits for the connection, until the try is given up at the latest. When a try at
    /// the machine is already under way this returns at once, and how it goes is told to
    /// whatever began it.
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
