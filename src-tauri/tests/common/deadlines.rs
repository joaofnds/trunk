//! The time a try at connecting to another machine may take, and the silence a link
//! to one may keep, passed when a test says so.

use std::sync::{Arc, Mutex};

use trunk_lib::machines::{Cut, Deadline, GiveUp, Listened, OutOfGrace};

/// A try at connecting that began and was not yet given up.
struct Begun {
    /// What the try is told through that its grace ran out, until it was told.
    out_of_grace: Option<OutOfGrace>,
    give_up: GiveUp,
}

/// The tries at connecting that began and were not yet given up, oldest first, and
/// what cuts each link that began to carry its server's messages and was not yet
/// cut.
#[derive(Clone, Default)]
pub(crate) struct Deadlines(Arc<Mutex<Vec<Begun>>>, Arc<Mutex<Vec<Cut>>>);

impl Deadlines {
    /// What the machines are given, so that no try is timed, and no link cut, by
    /// the clock.
    pub(crate) fn deadline(&self) -> Deadline {
        let begun = Arc::clone(&self.0);
        let links = Arc::clone(&self.1);

        Deadline::told_by(move |timed| {
            begun.lock().unwrap().push(Begun {
                out_of_grace: Some(timed.out_of_grace),
                give_up: timed.give_up,
            });
        })
        .and_silence_told_by(move |listened: Listened| links.lock().unwrap().push(listened.cut))
    }

    /// Every link that began before now has carried nothing for as long as a link
    /// may, and is cut. Returns how many that was. A link that was over already
    /// ignores it.
    pub(crate) fn silence_passes(&self) -> usize {
        let links = std::mem::take(&mut *self.1.lock().unwrap());
        let passed = links.len();
        for cut in links {
            cut();
        }

        passed
    }

    /// Every try that began before now runs out of grace, as it does once it has
    /// gone on for longer than goes unsaid. Returns how many were told so. A try
    /// that was over already ignores it.
    pub(crate) fn grace_passes(&self) -> usize {
        self.grace_passes_for_the_first(usize::MAX)
    }

    /// The oldest `count` of the tries not yet given up run out of grace, and
    /// none that began after them. Returns how many were told so, which leaves
    /// out each that was told before.
    pub(crate) fn grace_passes_for_the_first(&self, count: usize) -> usize {
        let told: Vec<OutOfGrace> = self
            .0
            .lock()
            .unwrap()
            .iter_mut()
            .take(count)
            .filter_map(|begun| begun.out_of_grace.take())
            .collect();
        let passed = told.len();
        for out_of_grace in told {
            out_of_grace();
        }

        passed
    }

    /// Give up every try that began before now, as its time running out does,
    /// which is after its grace ran out. Returns how many that was. A try that
    /// was over already ignores it.
    pub(crate) fn pass(&self) -> usize {
        let begun = std::mem::take(&mut *self.0.lock().unwrap());
        let passed = begun.len();
        for Begun {
            out_of_grace,
            give_up,
        } in begun
        {
            if let Some(out_of_grace) = out_of_grace {
                out_of_grace();
            }
            give_up();
        }

        passed
    }
}
