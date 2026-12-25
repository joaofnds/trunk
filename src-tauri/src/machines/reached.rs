use std::collections::HashMap;
use std::sync::{Arc, MutexGuard};

use super::connection::Connection;
use super::open_repositories::OpenRepositories;

pub(super) type Locked<'a> = MutexGuard<'a, HashMap<String, Reached>>;

/// A machine's connection, and the repositories the window has opened there. A
/// server holds a repository only once it was asked to open it, and leaves out of
/// its graph only the refs it was told to hide, so the connection that replaces one
/// that ended opens them again and hides in each what the window hid.
#[derive(Default)]
pub(super) struct Reached {
    pub(super) last_connection: Option<Arc<Connection>>,
    pub(super) open: OpenRepositories,
    /// The connection ended with repositories open and none could be made in its
    /// place, or none was within the grace of the try at making one, and the window
    /// was told so. A request is rejected where it is made from then on, and once
    /// no try is under way only `Connections::reconnect` makes one. It holds until a
    /// server there sends its first message, which is before that server has
    /// opened the repositories and before the window is told the machine is
    /// connected.
    pub(super) lost: bool,
    /// The connection was made with no request waiting for it, and the window has
    /// sent none on it since. When such a connection ends it is not made again at
    /// once, so a server that ends as soon as it starts is not started over and over
    /// with nothing between two starts.
    pub(super) unused: bool,
    /// A try at connecting to the machine is under way. The lock on the machines
    /// is let go for as long as a try waits for its connection, so that a machine
    /// that does not answer holds up nothing for another, and this says meanwhile
    /// that the machine has no connection to hand out and that no second try is to
    /// be made.
    /// A request for a machine that is not connected is answered at once all the
    /// same, until the try has heard from a server there. Any other request for the
    /// machine waits for the try to be over, and so does the thread that read the
    /// machine's last connection.
    pub(super) trying: Option<Trying>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Trying {
    Unanswered(u64),
    Answered,
}

impl Reached {
    pub(super) const fn keeps_a_request(&self) -> bool {
        self.trying.is_some() && !self.lost
    }

    pub(super) const fn may_be_tried_again(&self) -> bool {
        self.lost && self.trying.is_none()
    }

    pub(super) fn is_kept_waiting_by(&self, number: u64) -> bool {
        self.trying == Some(Trying::Unanswered(number)) && !self.lost && !self.open.is_empty()
    }

    pub(super) fn ended_with_repositories_open(&self) -> bool {
        self.connection().is_none() && !self.open.is_empty()
    }

    /// The connection a request is sent on. `None` when none was made yet and when
    /// the last one has ended.
    pub(super) fn connection(&self) -> Option<Arc<Connection>> {
        self.last_connection
            .clone()
            .filter(|connection| !connection.has_ended())
    }
}
