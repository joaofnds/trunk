//! The sessions a listener runs.

use std::collections::HashSet;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use tokio::process::Child;
use tokio::sync::{Notify, watch};

use super::say;
use crate::serve::door::Refused;

/// The sessions running, by process id, and whether the listener is ending.
#[derive(Clone)]
pub(crate) struct Sessions {
    running: Arc<Mutex<Running>>,
    changed: Arc<Notify>,
    ending: Arc<watch::Sender<bool>>,
}

#[derive(Default)]
struct Running {
    ids: HashSet<u32>,
    /// Sessions let in and not yet started.
    rooms: usize,
    ending: bool,
}

/// The place a session let in holds among those that run at once, from the
/// response that lets it in until it starts or fails to.
pub(crate) struct Room(Arc<Mutex<Running>>);

impl Drop for Room {
    fn drop(&mut self) {
        self.0.lock().unwrap().rooms -= 1;
    }
}

impl Default for Sessions {
    fn default() -> Self {
        Self {
            running: Arc::default(),
            changed: Arc::default(),
            ending: Arc::new(watch::Sender::new(false)),
        }
    }
}

impl Sessions {
    /// A room for a session, when fewer than `at_once` run or are let in and the
    /// listener is not ending.
    ///
    /// # Errors
    ///
    /// Returns the refusal when there is none.
    pub(super) fn room(&self, at_once: usize) -> Result<Room, Refused> {
        let mut running = self.running.lock().unwrap();
        if running.ending {
            return Err(Refused::Ending);
        }
        if running.ids.len() + running.rooms >= at_once {
            return Err(Refused::Full);
        }
        running.rooms += 1;
        drop(running);

        Ok(Room(Arc::clone(&self.running)))
    }

    /// Start a session in `room`, and return it with what says when it is to end,
    /// or `None` once the listener is ending.
    pub(super) fn start(
        &self,
        room: Room,
    ) -> std::io::Result<Option<(Child, watch::Receiver<bool>)>> {
        let mut running = self.running.lock().unwrap();
        running.rooms -= 1;
        std::mem::forget(room);
        if running.ending {
            return Ok(None);
        }

        let mut command =
            tokio::process::Command::from(trunk_git::child::command(std::env::current_exe()?));
        command
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        let session = command.spawn()?;
        let id = session
            .id()
            .expect("a session not yet waited for has an id");
        running.ids.insert(id);
        drop(running);
        say(&format!("session {id} began"));

        Ok(Some((session, self.ending.subscribe())))
    }

    pub(super) fn ended(&self, id: u32, status: std::io::Result<std::process::ExitStatus>) {
        self.running.lock().unwrap().ids.remove(&id);
        match status {
            Ok(status) => say(&format!("session {id} ended, {status}")),
            Err(error) => say(&format!("session {id} ended, {error}")),
        }
        self.changed.notify_waiters();
    }

    /// Start no more sessions, and tell each one running to end, which it does once
    /// each command it took has answered.
    pub(crate) fn end_each(&self) {
        self.running.lock().unwrap().ending = true;
        self.ending.send_replace(true);
    }

    /// Whether no session runs or has been let in.
    pub(crate) fn none_running(&self) -> bool {
        let running = self.running.lock().unwrap();

        running.ids.is_empty() && running.rooms == 0
    }

    /// Returns once no session runs.
    pub(crate) async fn all_ended(&self) {
        loop {
            let changed = self.changed.notified();
            if self.running.lock().unwrap().ids.is_empty() {
                return;
            }
            changed.await;
        }
    }
}
