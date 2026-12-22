use std::sync::Arc;

use super::Connections;
use super::attempt::Try;
use crate::machines::connection::Connection;
use crate::machines::notice::{Notice, Tell};
use crate::machines::reached::{Locked, Reached};
use crate::machines::{Refused, Settings};

impl Connections {
    /// Try once more to connect to `machine`, which is not connected. A try already
    /// under way is the one this asks for.
    pub(in crate::machines) fn reconnect(self: &Arc<Self>, machine: &str, tell: &Tell) {
        let reached = self.reached.lock().unwrap();
        let (Some(settings), Some(known)) = (&self.settings, reached.get(machine)) else {
            return;
        };
        if !known.may_be_tried_again() {
            return;
        }

        self.remake(reached, settings, machine, tell);
    }

    /// Make the connection of `machine` again at once after it ended, for the
    /// repositories the window has open there. A machine that has none open waits
    /// for its next request, one whose connection ended unused is not connected, and
    /// one a request found ended first was already seen to by that request, whose
    /// try is waited for.
    pub(in crate::machines) fn replace(self: &Arc<Self>, machine: &str, tell: &Tell) {
        let mut reached = self
            .tried
            .wait_while(self.reached.lock().unwrap(), |reached| {
                reached
                    .get(machine)
                    .is_some_and(|known| known.trying.is_some())
            })
            .unwrap();
        let (Some(settings), Some(known)) = (&self.settings, reached.get_mut(machine)) else {
            return;
        };
        if known.lost || !known.ended_with_repositories_open() {
            return;
        }
        if known.unused {
            known.lost = true;
            tell(Notice::not_connected(machine, None));
            return;
        }

        self.remake(reached, settings, machine, tell);
    }

    /// The connection made in place of the one of `machine` that ended, and the
    /// lock on the machines as it is held once that is known. The try is made on a
    /// thread of its own and waited for here as any request for the machine waits
    /// for one. So the request that finds the connection ended first is rejected
    /// with the rest when the try outlasts its grace, where one that made the try
    /// itself would wait for as long as the try went on.
    pub(super) fn remade_apart<'a>(
        self: &'a Arc<Self>,
        mut reached: Locked<'a>,
        settings: &Settings,
        machine: &str,
        tell: &Tell,
    ) -> (Locked<'a>, Result<Arc<Connection>, Refused>) {
        let trying = self.begins_a_try(&mut reached, machine);
        drop(reached);
        let (connections, settings, told) = (Arc::clone(self), settings.clone(), tell.clone());
        std::thread::Builder::new()
            .name("machine-remake".into())
            .spawn(move || connections.remakes(trying, &settings, &told))
            .expect("start the thread that connects again");

        let reached = self.once_no_try_keeps_a_request(machine);
        let made = reached
            .get(machine)
            .and_then(Reached::connection)
            .ok_or(Refused::Lost);

        (reached, made)
    }

    /// Make a connection to `machine` in place of the one that ended, for the
    /// repositories open there. It is made with no request waiting to be sent on
    /// it. When none was made the machine is not connected from then on, and `tell`
    /// is told so with why the try failed. A machine the window closed its last
    /// repository on while it was tried is forgotten instead, as the close would
    /// have forgotten it.
    fn remake(
        self: &Arc<Self>,
        mut reached: Locked<'_>,
        settings: &Settings,
        machine: &str,
        tell: &Tell,
    ) {
        let trying = self.begins_a_try(&mut reached, machine);
        drop(reached);

        self.remakes(trying, settings, tell);
    }

    /// What `remake` does once its try has begun, which is all of it that waits
    /// for the connection.
    fn remakes(self: &Arc<Self>, trying: Try, settings: &Settings, tell: &Tell) {
        let machine = trying.machine.clone();
        let (mut reached, made) = self.makes(trying, settings, tell);
        let known = reached
            .get_mut(&machine)
            .expect("a machine stays known while it is tried");

        match made {
            Ok(_) => known.unused = true,
            Err(_) if known.open.is_empty() => {
                reached.remove(&machine);
                tell(Notice::connected(&machine));
            }
            Err(unreachable) => {
                known.lost = true;
                tell(Notice::not_connected(&machine, Some(&unreachable)));
            }
        }
    }
}
