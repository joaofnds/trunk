use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use trunk_lib::machines::{Cut, Deadline, GiveUp, Listened, OutOfGrace};

struct Begun {
    out_of_grace: Option<OutOfGrace>,
    give_up: GiveUp,
}

#[derive(Default)]
struct Openings {
    waited_for: Mutex<Vec<GiveUp>>,
    more: Condvar,
}

#[derive(Clone, Default)]
pub(crate) struct Deadlines(Arc<Mutex<Vec<Begun>>>, Arc<Mutex<Vec<Cut>>>, Arc<Openings>);

const OPENING_BEGINS_WITHIN: Duration = Duration::from_mins(1);

impl Deadlines {
    pub(crate) fn deadline(&self) -> Deadline {
        let begun = Arc::clone(&self.0);
        let links = Arc::clone(&self.1);
        let openings = Arc::clone(&self.2);

        Deadline::told_by(move |timed| {
            begun.lock().unwrap().push(Begun {
                out_of_grace: Some(timed.out_of_grace),
                give_up: timed.give_up,
            });
        })
        .and_silence_told_by(move |listened: Listened| links.lock().unwrap().push(listened.cut))
        .and_openings_told_by(move |give_up| {
            openings.waited_for.lock().unwrap().push(give_up);
            openings.more.notify_all();
        })
    }

    pub(crate) fn opening_passes(&self) {
        let (mut waited_for, waited) = self
            .2
            .more
            .wait_timeout_while(
                self.2.waited_for.lock().unwrap(),
                OPENING_BEGINS_WITHIN,
                |openings| openings.is_empty(),
            )
            .unwrap();
        assert!(!waited.timed_out(), "no repository is being opened again");
        let give_up = waited_for.remove(0);
        drop(waited_for);

        give_up();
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
