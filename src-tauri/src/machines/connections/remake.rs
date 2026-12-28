use std::sync::Arc;

use super::Connections;
use super::attempt::Try;
use crate::machines::connection::Connection;
use crate::machines::notice::{Notice, Tell};
use crate::machines::reached::{Locked, Reached, Standing};
use crate::machines::{Refused, Settings};

impl Connections {
    /// The window waits for a word on a machine it takes to be lost, so one that is not is
    /// told as connected.
    pub(in crate::machines) fn reconnect(self: &Arc<Self>, machine: &str, tell: &Tell) {
        let Some(settings) = &self.settings else {
            return;
        };

        let reached = self.reached.lock().unwrap();
        let known = reached.get(machine);
        if known.is_some_and(Reached::is_being_tried) {
            return;
        }

        if !known.is_some_and(Reached::is_lost) {
            tell(Notice::connected(machine));
            return;
        }

        self.remake(reached, settings, machine, tell);
    }

    /// A machine that has none open waits for its next request, one whose connection
    /// ended unused is not connected, and one a request found ended first was already
    /// seen to by that request, whose try is waited for.
    pub(in crate::machines) fn replace(self: &Arc<Self>, machine: &str, tell: &Tell) {
        let mut reached = self
            .tried
            .wait_while(self.reached.lock().unwrap(), |reached| {
                reached.get(machine).is_some_and(Reached::is_being_tried)
            })
            .unwrap();
        let (Some(settings), Some(known)) = (&self.settings, reached.get_mut(machine)) else {
            return;
        };

        if known.is_lost() || !known.ended_with_repositories_open() {
            return;
        }

        if matches!(known.standing, Standing::Connected { unused: true, .. }) {
            known.standing = Standing::Lost;
            tell(Notice::not_connected(machine, None));
            return;
        }

        self.remake(reached, settings, machine, tell);
    }

    /// The try runs on a thread of its own, so the request that finds the connection
    /// ended is rejected with the rest when the try outlasts its grace.
    ///
    /// One that made the try itself would wait for as long as the try went on.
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

    fn remakes(self: &Arc<Self>, trying: Try, settings: &Settings, tell: &Tell) {
        let machine = trying.machine.clone();
        let (mut reached, made) = self.makes(trying, settings, tell);
        let known = reached
            .get_mut(&machine)
            .expect("a machine stays known while it is tried");

        let Err(unreachable) = made else {
            return;
        };

        if known.open.is_empty() {
            reached.remove(&machine);
            tell(Notice::connected(&machine));
        } else {
            known.standing = Standing::Lost;
            tell(Notice::not_connected(&machine, Some(&unreachable)));
        }
    }
}
