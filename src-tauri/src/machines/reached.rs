use std::collections::HashMap;
use std::sync::{Arc, MutexGuard};

use super::connection::Connection;
use super::open_repositories::OpenRepositories;

pub(super) type Locked<'a> = MutexGuard<'a, HashMap<String, Reached>>;

/// Where this Trunk stands with a machine, and the repositories the window has opened
/// there. A server holds a repository only once it was asked to open it, and leaves out of
/// its graph only the refs it was told to hide, so the connection that replaces one
/// that ended opens them again and hides in each what the window hid.
#[derive(Default)]
pub(super) struct Reached {
    pub(super) standing: Standing,
    pub(super) open: OpenRepositories,
}

#[derive(Default)]
pub(super) enum Standing {
    #[default]
    Idle,
    /// The try numbered `number` waits for a server there. The lock on the machines is let
    /// go for as long as it does, so that a machine that does not answer holds up nothing
    /// for another. A request for the machine waits for the try to be over, unless the
    /// window was `told_lost`, when it is rejected where it is made.
    Connecting { number: u64, told_lost: bool },
    /// A server there sent its first message, and the try has it open the repositories
    /// again. Each request waits for the try to be over, so one the window makes when it
    /// hears the server was replaced is sent on the new connection.
    Reopening,
    /// The connection may have ended with nothing done about it yet. While it is `unused`,
    /// the window has sent no request on it, and when it ends it is not made again at once,
    /// so a server that ends as soon as it starts is not started over and over with nothing
    /// between two starts.
    Connected {
        connection: Arc<Connection>,
        unused: bool,
    },
    /// The connection ended with repositories open and none could be made in its place, and
    /// the window was told so. A request is rejected where it is made, and only
    /// `Connections::reconnect` tries again.
    Lost,
}

impl Reached {
    pub(super) const fn is_lost(&self) -> bool {
        matches!(
            self.standing,
            Standing::Lost
                | Standing::Connecting {
                    told_lost: true,
                    ..
                }
        )
    }

    pub(super) const fn is_being_tried(&self) -> bool {
        matches!(
            self.standing,
            Standing::Connecting { .. } | Standing::Reopening
        )
    }

    pub(super) const fn keeps_a_request(&self) -> bool {
        self.is_being_tried() && !self.is_lost()
    }

    pub(super) const fn may_be_tried_again(&self) -> bool {
        matches!(self.standing, Standing::Lost)
    }

    pub(super) fn ended_with_repositories_open(&self) -> bool {
        self.connection().is_none() && !self.open.is_empty()
    }

    /// The connection a request is sent on. `None` when none was made yet and when
    /// the last one has ended.
    pub(super) fn connection(&self) -> Option<Arc<Connection>> {
        match &self.standing {
            Standing::Connected { connection, .. } if !connection.has_ended() => {
                Some(Arc::clone(connection))
            }
            _ => None,
        }
    }

    pub(super) fn begins_a_try(&mut self, number: u64) {
        self.standing = Standing::Connecting {
            number,
            told_lost: self.is_lost(),
        };
    }

    /// Whether the try numbered `number` is lost from now on, for having kept the window
    /// waiting too long. A try that is over, or that a server has answered, is none that
    /// keeps the window waiting.
    pub(super) fn outlasts_its_grace(&mut self, number: u64) -> bool {
        match &mut self.standing {
            Standing::Connecting {
                number: under_way,
                told_lost,
            } if *under_way == number && !*told_lost && !self.open.is_empty() => {
                *told_lost = true;
                true
            }
            _ => false,
        }
    }

    pub(super) fn mark_answered(&mut self) {
        self.standing = Standing::Reopening;
    }

    /// The machine as it stood before a try that made no connection.
    pub(super) fn gives_up_its_try(&mut self) {
        if self.is_being_tried() {
            self.standing = if self.is_lost() {
                Standing::Lost
            } else {
                Standing::Idle
            };
        }
    }

    pub(super) const fn mark_used(&mut self) {
        if let Standing::Connected { unused, .. } = &mut self.standing {
            *unused = false;
        }
    }
}
