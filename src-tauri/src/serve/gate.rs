//! How many requests the server has admitted, how many of those are still running,
//! what it still owes its viewer, and whether it has ended.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// The server ends once the gate is closed, no command is running, and nothing is
/// still owed to a viewer that could read it.
pub(super) struct Gate {
    bound: usize,
    counts: Mutex<Counts>,
    changed: Condvar,
}

struct Counts {
    admitted: usize,
    running: usize,
    owed: usize,
    open: bool,
    abandoned: bool,
}

impl Counts {
    const fn admit(&mut self, bound: usize) -> Result<(), NotAdmitted> {
        if !self.open {
            return Err(NotAdmitted::Closed);
        }

        if self.admitted == bound {
            return Err(NotAdmitted::Full);
        }

        self.admitted += 1;
        self.running += 1;
        Ok(())
    }

    const fn ended(&self) -> bool {
        let owes_a_viewer = self.owed > 0 && !self.abandoned;
        !self.open && self.running == 0 && !owes_a_viewer
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NotAdmitted {
    /// As many requests as the bound allows hold a place.
    Full,
    Closed,
}

impl Gate {
    pub(super) fn new(bound: usize) -> Arc<Self> {
        Arc::new(Self {
            bound,
            counts: Mutex::new(Counts {
                admitted: 0,
                running: 0,
                owed: 0,
                open: true,
                abandoned: false,
            }),
            changed: Condvar::new(),
        })
    }

    pub(super) const fn bound(&self) -> usize {
        self.bound
    }

    pub(super) fn admit(self: &Arc<Self>) -> Result<Place, NotAdmitted> {
        self.counts().admit(self.bound)?;

        Ok(Place {
            gate: Arc::clone(self),
            running: true,
        })
    }

    /// Count a message the viewer is owed. The server does not end while the
    /// returned token lives, unless what is owed was abandoned.
    pub(crate) fn owe(self: &Arc<Self>) -> Owed {
        self.change(|counts| counts.owed += 1);

        Owed {
            gate: Arc::clone(self),
        }
    }

    /// Admit nothing more. The server ends once what was admitted has finished.
    pub(super) fn close(&self) {
        self.change(|counts| counts.open = false);
    }

    /// Stop waiting for what is owed to be written, because no viewer can read it.
    pub(crate) fn abandon(&self) {
        self.change(|counts| counts.abandoned = true);
    }

    pub(crate) fn wait_until_ended(&self) {
        let ended = self
            .changed
            .wait_while(self.counts(), |counts| !counts.ended());
        drop(ended.expect("no thread panics while it holds the counts"));
    }

    fn change(&self, change: impl FnOnce(&mut Counts)) {
        change(&mut self.counts());
        self.changed.notify_all();
    }

    fn counts(&self) -> MutexGuard<'_, Counts> {
        self.counts
            .lock()
            .expect("no thread panics while it holds the counts")
    }
}

/// One admitted request's place among those the bound allows. It is given up when
/// the request's reply comes to its turn to be written, so the bound counts replies
/// that wait behind a slow one, and a viewer that reads a reply may send its next
/// request at once.
pub(crate) struct Place {
    gate: Arc<Gate>,
    running: bool,
}

impl Place {
    /// The command has answered.
    pub(super) fn finished(&mut self) {
        if self.running {
            self.running = false;
            self.gate.change(|counts| counts.running -= 1);
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.finished();
        self.gate.change(|counts| counts.admitted -= 1);
    }
}

/// One message the viewer is owed, from the moment it is handed over to be written
/// until its last byte is flushed.
pub(crate) struct Owed {
    gate: Arc<Gate>,
}

impl Drop for Owed {
    fn drop(&mut self) {
        self.gate.change(|counts| counts.owed -= 1);
    }
}

#[cfg(test)]
mod tests;
