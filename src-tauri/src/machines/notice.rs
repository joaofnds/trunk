use std::ops::Deref;
use std::sync::Arc;

use serde::Serialize;

use super::{Name, reach};
use crate::watcher::RepoChanged;

/// What the window is told about another machine, as an event of its own that
/// carries this.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Notice {
    /// A repository there changed, told as `repo-changed`.
    Repository(Change),
    /// The review store there was written, told as the `reviews-changed` that
    /// carries no repository, which every tab reads its reviews again for.
    Reviews,
    /// Whether the repositories the window has open on a machine can be reached,
    /// told as `machine-connection-changed`.
    Machine(Link),
}

impl Notice {
    /// A change the repository's server reported.
    pub(super) const fn of(change: RepoChanged) -> Self {
        Self::Repository(Change {
            change,
            server_replaced: false,
        })
    }

    /// The server of the repository at `path` on `machine` was replaced. Anything
    /// in it may have changed while it had none.
    pub(super) fn server_replaced(machine: &str, path: &str) -> Self {
        Self::Repository(Change {
            change: RepoChanged::whole_repo(Name { machine, path }.to_string()),
            server_replaced: true,
        })
    }

    /// The window has repositories open on `machine` and no connection to them,
    /// with `why` the try at making one failed, when one was made.
    pub(super) fn not_connected(machine: &str, why: Option<&std::io::Error>) -> Self {
        Self::Machine(Link {
            machine: machine.into(),
            connected: false,
            reason: why.map(ToString::to_string),
            needs_a_change: why.is_some_and(reach::needs_a_change),
        })
    }

    /// `machine` is connected again, or the window closed the last repository it
    /// could not reach there.
    pub(super) fn connected(machine: &str) -> Self {
        Self::Machine(Link {
            machine: machine.into(),
            connected: true,
            reason: None,
            needs_a_change: false,
        })
    }
}

/// Whether the repositories the window has open on a machine can be reached.
#[derive(Debug, Clone, Serialize)]
pub struct Link {
    machine: String,
    /// False while the window has repositories open there that no connection reaches.
    connected: bool,
    /// Why the last try at connecting failed, in the words the user is shown.
    /// `None` when the machine is not connected with no try made.
    reason: Option<String>,
    /// The last try failed for something a later try alone does not mend, such as
    /// Tailscale off on this machine or Trunk not serving on that one.
    needs_a_change: bool,
}

/// A change in a repository on another machine, in the shape of the window's own
/// `repo-changed`.
#[derive(Debug, Clone, Serialize)]
pub struct Change {
    #[serde(flatten)]
    change: RepoChanged,
    /// The server that answered for the repository ended and this one took its place.
    /// A server numbers its graphs from its own start, so the window forgets the
    /// number of the graph it shows and reads again what it shows.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    server_replaced: bool,
}

/// What the window is told through, shared by every thread that has something to
/// tell it of a machine.
#[derive(Clone)]
pub(super) struct Tell(Arc<dyn Fn(Notice) + Send + Sync>);

impl Tell {
    pub(super) fn new(tell: impl Fn(Notice) + Send + Sync + 'static) -> Self {
        Self(Arc::new(tell))
    }
}

impl Deref for Tell {
    type Target = dyn Fn(Notice) + Send + Sync;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

#[cfg(test)]
mod tests;
