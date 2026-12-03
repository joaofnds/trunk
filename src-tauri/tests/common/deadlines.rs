//! The time a try at connecting to another machine may take, passed when a test
//! says so.

use std::sync::{Arc, Mutex};

use trunk_lib::machines::{Deadline, GiveUp};

/// The tries at connecting that began and were not yet given up.
#[derive(Clone, Default)]
pub struct Deadlines(Arc<Mutex<Vec<GiveUp>>>);

impl Deadlines {
    /// What the machines are given, so that no try is given up by the clock.
    pub fn deadline(&self) -> Deadline {
        let begun = Arc::clone(&self.0);

        Deadline::told_by(move |give_up| begun.lock().unwrap().push(give_up))
    }

    /// Give up every try that began before now, as its time running out does.
    /// Returns how many that was. A try that was over already ignores it.
    pub fn pass(&self) -> usize {
        let begun = std::mem::take(&mut *self.0.lock().unwrap());
        let passed = begun.len();
        for give_up in begun {
            give_up();
        }

        passed
    }
}
