//! How long a try at connecting to a machine may take.

use std::time::Duration;

/// How long a try at connecting waits for the server's first message.
///
/// A machine that drops what it is sent says nothing, so without this a try lasts
/// for as long as its connection goes on waiting.
const TIME_FOR_A_TRY: Duration = Duration::from_secs(10);

/// How long a try at connecting again, after a connection ended, goes on before
/// the window is told the machine is not connected.
///
/// A try that is over sooner is one the user never hears of. One that is not
/// leaves every command for the machine waiting with nothing on screen to say why.
const GRACE_FOR_A_TRY: Duration = Duration::from_secs(2);

/// What a try at connecting is told through that its grace has run out.
pub type OutOfGrace = Box<dyn FnOnce() + Send>;

/// What a try at connecting is given up through.
pub type GiveUp = Box<dyn FnOnce() + Send>;

/// What a try at connecting is told as its time passes. A try that is over
/// ignores both.
pub struct Timed {
    /// Called once the try has gone on for longer than goes unsaid.
    pub out_of_grace: OutOfGrace,
    /// Called once the try has had its time, which is after its grace ran out.
    pub give_up: GiveUp,
}

/// What tells each try at connecting that its grace has run out, and gives it up
/// once it has had its time.
pub struct Deadline(Box<dyn Fn(Timed) + Send + Sync>);

impl Deadline {
    /// Each try is out of grace `GRACE_FOR_A_TRY` of the machine's clock after it
    /// began, and is given up `TIME_FOR_A_TRY` after it began.
    #[must_use]
    pub fn by_the_clock() -> Self {
        Self::after(GRACE_FOR_A_TRY, TIME_FOR_A_TRY)
    }

    /// Each try is out of grace `grace` of the machine's clock after it began, and
    /// is given up `time` after it began.
    fn after(grace: Duration, time: Duration) -> Self {
        Self::told_by(move |timed| {
            std::thread::Builder::new()
                .name("machine-deadline".into())
                .spawn(move || {
                    std::thread::sleep(grace);
                    (timed.out_of_grace)();

                    std::thread::sleep(time.saturating_sub(grace));
                    (timed.give_up)();
                })
                .expect("start the thread that times a try");
        })
    }

    /// `began` is handed what each try is told through as the try begins. It calls
    /// the one when the try's grace has run out, and the other when the try has
    /// had its time.
    pub fn told_by(began: impl Fn(Timed) + Send + Sync + 'static) -> Self {
        Self(Box::new(began))
    }

    /// A try began. `timed` is called as its time passes, and a try that is over
    /// by then ignores the call.
    pub(super) fn begins(&self, timed: Timed) {
        (self.0)(timed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_try_is_told_its_grace_ran_out_and_then_given_up_as_the_clock_says() {
        let deadline = Deadline::after(Duration::from_millis(1), Duration::from_millis(2));
        let (told, passed) = std::sync::mpsc::channel();
        let given_up = told.clone();

        deadline.begins(Timed {
            out_of_grace: Box::new(move || told.send("out of grace").unwrap()),
            give_up: Box::new(move || given_up.send("given up").unwrap()),
        });

        assert_eq!(passed.recv().unwrap(), "out of grace");
        assert_eq!(passed.recv().unwrap(), "given up");
    }
}
