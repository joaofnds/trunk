//! How long a try at connecting to a machine may take.

use std::time::Duration;

/// How long a try at connecting waits for the server's first message.
///
/// A machine that drops what it is sent says nothing, so without this a try lasts
/// for as long as its `ssh` goes on waiting.
pub const TIME_FOR_A_TRY: Duration = Duration::from_secs(10);

/// What a try at connecting is given up through.
pub type GiveUp = Box<dyn FnOnce() + Send>;

/// What gives up each try at connecting that has had `TIME_FOR_A_TRY`.
pub struct Deadline(Box<dyn Fn(GiveUp) + Send + Sync>);

impl Deadline {
    /// Each try is given up `TIME_FOR_A_TRY` of the machine's clock after it began.
    #[must_use]
    pub fn by_the_clock() -> Self {
        Self::told_by(|give_up| {
            std::thread::spawn(move || {
                std::thread::sleep(TIME_FOR_A_TRY);
                give_up();
            });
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
