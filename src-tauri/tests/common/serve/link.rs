use std::io::Write;
use std::sync::{Arc, Condvar, Mutex};

use super::waiting::DEADLINE;

/// The test's hold on a server's output: while it carries nothing, a write to it
/// waits, as one does on a link that has stopped carrying bytes without closing.
pub(crate) struct Link(Arc<Carrying>);

struct Carrying {
    state: Mutex<LinkState>,
    changed: Condvar,
}

struct LinkState {
    stopped: bool,
    writes_waiting: usize,
}

impl Link {
    /// Put the link in front of `onto`, carrying.
    pub(crate) fn onto<W: Write>(onto: W) -> (Carried<W>, Self) {
        let carrying = Arc::new(Carrying {
            state: Mutex::new(LinkState {
                stopped: false,
                writes_waiting: 0,
            }),
            changed: Condvar::new(),
        });
        let carried = Carried {
            carrying: Arc::clone(&carrying),
            onto,
        };

        (carried, Self(carrying))
    }

    pub(crate) fn stops_carrying(&self) {
        self.0.state.lock().unwrap().stopped = true;
    }

    pub(crate) fn carries_again(&self) {
        self.0.state.lock().unwrap().stopped = false;
        self.0.changed.notify_all();
    }

    /// Wait until the server is in a write the link is not carrying.
    pub(crate) fn until_a_write_waits(&self) {
        let nothing_written = self
            .0
            .changed
            .wait_timeout_while(self.0.state.lock().unwrap(), DEADLINE, |state| {
                state.writes_waiting == 0
            })
            .unwrap()
            .1
            .timed_out();

        assert!(!nothing_written, "the server wrote nothing to the link");
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.carries_again();
    }
}

pub(crate) struct Carried<W> {
    carrying: Arc<Carrying>,
    onto: W,
}

impl<W: Write> Write for Carried<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut state = self.carrying.state.lock().unwrap();
        if state.stopped {
            state.writes_waiting += 1;
            self.carrying.changed.notify_all();
            state = self
                .carrying
                .changed
                .wait_while(state, |state| state.stopped)
                .unwrap();
            state.writes_waiting -= 1;
        }
        drop(state);

        self.onto.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.onto.flush()
    }
}
