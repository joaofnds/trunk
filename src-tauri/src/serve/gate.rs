//! How many requests the server has admitted, how many of those are still running,
//! what it still owes its viewer, and whether it has ended.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// The server ends once the gate is closed, no command is running, and nothing is
/// still owed to a viewer that could read it.
pub struct Gate {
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
pub enum NotAdmitted {
    /// As many requests as the bound allows hold a place.
    Full,
    Closed,
}

impl Gate {
    pub fn new(bound: usize) -> Arc<Self> {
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

    pub const fn bound(&self) -> usize {
        self.bound
    }

    pub fn admit(self: &Arc<Self>) -> Result<Place, NotAdmitted> {
        self.counts().admit(self.bound)?;

        Ok(Place {
            gate: Arc::clone(self),
            running: true,
        })
    }

    /// Count a message the viewer is owed. The server does not end while the
    /// returned token lives, unless what is owed was abandoned.
    pub fn owe(self: &Arc<Self>) -> Owed {
        self.change(|counts| counts.owed += 1);

        Owed {
            gate: Arc::clone(self),
        }
    }

    /// Admit nothing more. The server ends once what was admitted has finished.
    pub fn close(&self) {
        self.change(|counts| counts.open = false);
    }

    /// Stop waiting for what is owed to be written, because no viewer can read it.
    pub fn abandon(&self) {
        self.change(|counts| counts.abandoned = true);
    }

    pub fn wait_until_ended(&self) {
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
pub struct Place {
    gate: Arc<Gate>,
    running: bool,
}

impl Place {
    /// The command has answered.
    pub fn finished(&mut self) {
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
pub struct Owed {
    gate: Arc<Gate>,
}

impl Drop for Owed {
    fn drop(&mut self) {
        self.gate.change(|counts| counts.owed -= 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn admitted(gate: &Arc<Gate>) -> Place {
        gate.admit()
            .unwrap_or_else(|refused| panic!("the gate is {refused:?}"))
    }

    fn ended(gate: &Gate) -> bool {
        gate.counts().ended()
    }

    #[test]
    fn admits_requests_up_to_the_bound_and_refuses_the_next() {
        let gate = Gate::new(2);
        let _first = admitted(&gate);
        let _second = admitted(&gate);

        let third = gate.admit();

        assert_eq!(third.err(), Some(NotAdmitted::Full));
    }

    #[test]
    fn a_request_keeps_its_place_after_its_command_has_answered() {
        let gate = Gate::new(1);
        let mut place = admitted(&gate);

        place.finished();

        assert_eq!(gate.admit().err(), Some(NotAdmitted::Full));
    }

    #[test]
    fn a_place_given_up_is_free_for_the_next_request() {
        let gate = Gate::new(1);
        let place = admitted(&gate);

        drop(place);

        assert!(gate.admit().is_ok());
    }

    #[test]
    fn a_closed_gate_admits_nothing() {
        let gate = Gate::new(1);

        gate.close();

        assert_eq!(gate.admit().err(), Some(NotAdmitted::Closed));
    }

    #[test]
    fn an_open_gate_has_not_ended() {
        let gate = Gate::new(1);

        assert!(!ended(&gate));
    }

    #[test]
    fn a_closed_gate_with_nothing_admitted_has_ended() {
        let gate = Gate::new(1);

        gate.close();

        assert!(ended(&gate));
    }

    #[test]
    fn a_closed_gate_has_not_ended_while_a_command_runs() {
        let gate = Gate::new(1);
        let _place = admitted(&gate);

        gate.close();

        assert!(!ended(&gate));
    }

    #[test]
    fn a_closed_gate_has_not_ended_while_a_reply_is_owed_after_its_place_was_given_up() {
        let gate = Gate::new(1);
        let place = admitted(&gate);
        let _owed = gate.owe();
        drop(place);

        gate.close();

        assert!(!ended(&gate));
    }

    #[test]
    fn a_closed_gate_has_ended_once_nothing_is_owed() {
        let gate = Gate::new(1);
        let place = admitted(&gate);
        let owed = gate.owe();
        drop(place);
        gate.close();

        drop(owed);

        assert!(ended(&gate));
    }

    #[test]
    fn what_is_owed_to_nobody_who_can_read_it_does_not_keep_the_gate_from_ending() {
        let gate = Gate::new(1);
        let _owed = gate.owe();
        gate.close();

        gate.abandon();

        assert!(ended(&gate));
    }

    #[test]
    fn a_running_command_keeps_the_gate_from_ending_when_nobody_can_read_its_reply() {
        let gate = Gate::new(1);
        let _place = admitted(&gate);
        gate.close();

        gate.abandon();

        assert!(!ended(&gate));
    }

    #[test]
    fn a_waiter_is_let_go_when_the_gate_ends() {
        let gate = Gate::new(1);
        let owed = gate.owe();
        gate.close();
        let waiting = Arc::clone(&gate);
        let waiter = std::thread::spawn(move || waiting.wait_until_ended());

        drop(owed);

        waiter.join().unwrap();
    }
}
