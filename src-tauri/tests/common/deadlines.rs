use std::sync::{Arc, Mutex};

use trunk_lib::machines::{Cut, Deadline, GiveUp, Listened, OutOfGrace};

struct Begun {
    out_of_grace: Option<OutOfGrace>,
    give_up: GiveUp,
}

#[derive(Clone, Default)]
pub(crate) struct Deadlines(Arc<Mutex<Vec<Begun>>>, Arc<Mutex<Vec<Cut>>>);

impl Deadlines {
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

    pub(crate) fn silence_passes(&self) -> usize {
        let links = std::mem::take(&mut *self.1.lock().unwrap());
        let passed = links.len();
        for cut in links {
            cut();
        }

        passed
    }

    pub(crate) fn grace_passes(&self) -> usize {
        self.grace_passes_for_the_first(usize::MAX)
    }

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
