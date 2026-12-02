//! How many requests the server has admitted, how many of those are still running,
//! and whether it has ended.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// The server ends once the gate is closed, no command is running, and no reply is
/// still owed to a viewer that could read it.
pub struct Gate {
    bound: usize,
    counts: Mutex<Counts>,
    changed: Condvar,
}

struct Counts {
    admitted: usize,
    running: usize,
    open: bool,
    replies_awaited: bool,
}

impl Counts {
    const fn admit(&mut self, bound: usize) -> Result<(), Closed> {
        if !self.open {
            return Err(Closed::Ending);
        }
        if self.admitted == bound {
            return Err(Closed::Busy);
        }

        self.admitted += 1;
        self.running += 1;
        Ok(())
    }

    const fn ended(&self) -> bool {
        let replies_owed = self.replies_awaited && self.admitted > 0;
        !self.open && self.running == 0 && !replies_owed
    }
}

/// Why a request was not admitted.
#[derive(Debug, PartialEq, Eq)]
pub enum Closed {
    /// As many requests as the bound allows are already admitted.
    Busy,
    /// The gate was closed.
    Ending,
}

impl Gate {
    pub fn new(bound: usize) -> Arc<Self> {
        Arc::new(Self {
            bound,
            counts: Mutex::new(Counts {
                admitted: 0,
                running: 0,
                open: true,
                replies_awaited: true,
            }),
            changed: Condvar::new(),
        })
    }

    pub const fn bound(&self) -> usize {
        self.bound
    }

    /// Take a place for a request that is about to run.
    pub fn admit(self: &Arc<Self>) -> Result<Place, Closed> {
        self.counts().admit(self.bound)?;

        Ok(Place {
            gate: Arc::clone(self),
            running: true,
        })
    }

    /// Admit nothing more. The server ends once what was admitted has finished.
    pub fn close(&self) {
        self.change(|counts| counts.open = false);
    }

    /// Stop waiting for replies to be written, because no viewer can read them.
    pub fn abandon_replies(&self) {
        self.change(|counts| counts.replies_awaited = false);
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

/// One admitted request's place, held until its reply is written.
pub struct Place {
    gate: Arc<Gate>,
    running: bool,
}

impl Place {
    /// The command has answered. Its reply is not written yet.
    pub fn finished(&mut self) {
        if std::mem::take(&mut self.running) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn admitted(gate: &Arc<Gate>) -> Place {
        gate.admit()
            .unwrap_or_else(|closed| panic!("the gate is {closed:?}"))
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

        assert_eq!(third.err(), Some(Closed::Busy));
    }

    #[test]
    fn a_request_keeps_its_place_until_its_reply_is_written() {
        let gate = Gate::new(1);
        let mut place = admitted(&gate);

        place.finished();

        assert_eq!(gate.admit().err(), Some(Closed::Busy));
    }

    #[test]
    fn a_written_reply_frees_its_place() {
        let gate = Gate::new(1);
        let place = admitted(&gate);

        drop(place);

        assert!(gate.admit().is_ok());
    }

    #[test]
    fn a_closed_gate_admits_nothing() {
        let gate = Gate::new(1);

        gate.close();

        assert_eq!(gate.admit().err(), Some(Closed::Ending));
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
    fn a_closed_gate_has_not_ended_while_a_reply_is_unwritten() {
        let gate = Gate::new(1);
        let mut place = admitted(&gate);
        place.finished();

        gate.close();

        assert!(!ended(&gate));
    }

    #[test]
    fn a_closed_gate_ends_when_the_last_reply_is_written() {
        let gate = Gate::new(1);
        let place = admitted(&gate);
        gate.close();

        drop(place);

        gate.wait_until_ended();
    }

    #[test]
    fn an_unwritten_reply_nobody_can_read_does_not_keep_the_gate_from_ending() {
        let gate = Gate::new(1);
        let mut place = admitted(&gate);
        place.finished();
        gate.close();

        gate.abandon_replies();

        gate.wait_until_ended();
    }

    #[test]
    fn a_running_command_keeps_the_gate_from_ending_when_nobody_can_read_its_reply() {
        let gate = Gate::new(1);
        let _place = admitted(&gate);
        gate.close();

        gate.abandon_replies();

        assert!(!ended(&gate));
    }
}
