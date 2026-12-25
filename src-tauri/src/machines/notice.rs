use std::ops::Deref;
use std::sync::Arc;

use serde::Serialize;
use ts_rs::TS;

use super::{Name, reach};
use crate::watcher::RepoChanged;

/// What the window is told about another machine, as an event of its own.
pub enum Notice {
    /// A repository there changed, told as `repo-changed`.
    Repository(RepoChanged),
    /// The review store there was written, told as the `reviews-changed` that
    /// carries no repository, which every tab reads its reviews again for.
    Reviews,
    /// Whether the repositories the window has open on a machine can be reached,
    /// told as `machine-connection-changed`.
    Machine(Link),
}

impl Notice {
    /// The server of `repository` was replaced. Anything in it may have changed while
    /// it had none.
    pub(super) fn server_replaced(repository: &Name<'_>) -> Self {
        Self::Repository(RepoChanged {
            server_replaced: true,
            ..RepoChanged::whole_repo(repository.to_string().into())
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
#[derive(Debug, Clone, Serialize, TS)]
#[ts(rename = "MachineLink")]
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
