//! How long a try at connecting to a machine may take.

use std::time::Duration;

/// How long a try at connecting waits for the server's first message.
///
/// A machine that drops what it is sent says nothing, so without this a try lasts
/// for as long as its `ssh` goes on waiting.
const TIME_FOR_A_TRY: Duration = Duration::from_secs(10);

/// What a try at connecting is given up through.
pub type GiveUp = Box<dyn FnOnce() + Send>;

/// What gives up each try at connecting that has had its time.
pub struct Deadline(Box<dyn Fn(GiveUp) + Send + Sync>);

impl Deadline {
    /// Each try is given up `TIME_FOR_A_TRY` of the machine's clock after it began.
    #[must_use]
    pub fn by_the_clock() -> Self {
        Self::after(TIME_FOR_A_TRY)
    }

    /// Each try is given up `time` of the machine's clock after it began.
    fn after(time: Duration) -> Self {
        Self::told_by(move |give_up| {
            std::thread::Builder::new()
                .name("machine-deadline".into())
                .spawn(move || {
                    std::thread::sleep(time);
                    give_up();
                })
                .expect("start the thread that gives a try up");
        })
    }

    /// `began` is handed what gives up each try as the try begins, and calls it
    /// when the try has had its time.
    pub fn told_by(began: impl Fn(GiveUp) + Send + Sync + 'static) -> Self {
        Self(Box::new(began))
    }

    /// A try began, and `give_up` is called once it has had its time. A try that
    /// is over by then ignores the call.
    pub(super) fn begins(&self, give_up: GiveUp) {
        (self.0)(give_up);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_try_is_given_up_once_the_clock_says_it_has_had_its_time() {
        let deadline = Deadline::after(Duration::from_millis(1));
        let (given_up, gave_up) = std::sync::mpsc::channel();

        deadline.begins(Box::new(move || given_up.send(()).unwrap()));

        gave_up.recv().unwrap();
    }
}
