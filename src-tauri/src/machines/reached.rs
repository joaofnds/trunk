use std::collections::HashMap;
use std::sync::{Arc, MutexGuard};

use super::connection::Connection;
use super::open_repositories::OpenRepositories;

/// The machines reached, for as long as the lock on them is held.
pub(super) type Locked<'a> = MutexGuard<'a, HashMap<String, Reached>>;

/// A machine's connection, and the repositories the window has opened there. A
/// server holds a repository only once it was asked to open it, and leaves out of
/// its graph only the refs it was told to hide, so the connection that replaces one
/// that ended opens them again and hides in each what the window hid.
#[derive(Default)]
pub(super) struct Reached {
    /// The connection made last, which may have ended. `None` until a first one
    /// was made.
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

/// How far the try under way at a machine has come.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Trying {
    /// The try with this number has heard from no server.
    Unanswered(u64),
    Answered,
}

impl Reached {
    /// Whether a request for the machine waits before it is answered: a try at
    /// connecting is under way that may yet hand the request a connection, since
    /// the machine was connected until now or its server has answered the try.
    pub(super) const fn keeps_a_request(&self) -> bool {
        self.trying.is_some() && !self.lost
    }

    /// Whether one more try at connecting is made when the window asks for one:
    /// the machine is not connected, and no try is under way already.
    pub(super) const fn may_be_tried_again(&self) -> bool {
        self.lost && self.trying.is_none()
    }

    /// Whether the try numbered `number` is one the window waits for without
    /// having heard of it: no server has answered it, the window has repositories
    /// open on the machine, and it was not told the machine is not connected. The
    /// first try at a machine is none, since nothing is open there until it is over.
    pub(super) fn is_kept_waiting_by(&self, number: u64) -> bool {
        self.trying == Some(Trying::Unanswered(number)) && !self.lost && !self.open.is_empty()
    }

    /// Whether its connection ended with repositories open, which is when one is
    /// made in its place with no request.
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
