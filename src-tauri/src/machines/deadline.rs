use std::convert::Infallible;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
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

/// How many beats in a row a link may carry nothing before it is cut. A server
/// beats whether or not it has anything else to say, so a link that carries
/// nothing for this long reaches no server, as one to a machine whose lid was
/// closed or that left the network does, and which no close ever ends.
const SILENT_BEATS: u32 = 3;

struct Allowed {
    grace: Duration,
    time: Duration,
}

pub type OutOfGrace = Box<dyn FnOnce() + Send>;

pub type GiveUp = Box<dyn FnOnce() + Send>;

pub struct Timed {
    pub out_of_grace: OutOfGrace,
    pub give_up: GiveUp,
}

pub type Cut = Box<dyn FnOnce() + Send>;

#[derive(Clone, Default)]
pub struct Heard(Arc<AtomicBool>);

impl Heard {
    pub(crate) fn something(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub(super) fn since_asked(&self) -> bool {
        self.0.swap(false, Ordering::SeqCst)
    }
}

pub struct Listened {
    pub beat: Duration,
    pub heard: Heard,
    pub cut: Cut,
    /// Its other end goes once the link is over, and nothing listens from then on.
    pub over: mpsc::Receiver<Infallible>,
}

#[derive(Default)]
struct Quiet(u32);

impl Quiet {
    /// A beat went by in which something arrived or nothing did, as `heard` says.
    /// Returns whether the link has now carried nothing for long enough to cut.
    const fn after_a_beat(&mut self, heard: bool) -> bool {
        if heard {
            self.0 = 0;
            return false;
        }

        self.0 += 1;
        self.0 >= SILENT_BEATS
    }
}

pub struct Deadline {
    began: Box<dyn Fn(Timed) + Send + Sync>,
    listened: Box<dyn Fn(Listened) + Send + Sync>,
}

impl Deadline {
    #[must_use]
    pub(crate) fn by_the_clock() -> Self {
        Self::after(Allowed {
            grace: GRACE_FOR_A_TRY,
            time: TIME_FOR_A_TRY,
        })
        .and_silence_told_by(listen_by_the_clock)
    }

    #[expect(clippy::disallowed_methods, reason = "this is the real wait")]
    fn after(Allowed { grace, time }: Allowed) -> Self {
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
    /// No link is cut for its silence until `and_silence_told_by` says how.
    pub fn told_by(began: impl Fn(Timed) + Send + Sync + 'static) -> Self {
        Self {
            began: Box::new(began),
            listened: Box::new(drop),
        }
    }

    #[must_use]
    pub fn and_silence_told_by(self, listened: impl Fn(Listened) + Send + Sync + 'static) -> Self {
        Self {
            listened: Box::new(listened),
            ..self
        }
    }

    pub(super) fn begins(&self, timed: Timed) {
        (self.began)(timed);
    }

    pub(super) fn listens(&self, listened: Listened) {
        (self.listened)(listened);
    }
}

fn listen_by_the_clock(listened: Listened) {
    let Listened {
        beat,
        heard,
        cut,
        over,
    } = listened;

    std::thread::Builder::new()
        .name("machine-silence".into())
        .spawn(move || {
            let mut quiet = Quiet::default();
            while over.recv_timeout(beat) == Err(mpsc::RecvTimeoutError::Timeout) {
                if quiet.after_a_beat(heard.since_asked()) {
                    cut();
                    return;
                }
            }
        })
        .expect("start the thread that listens to a link");
}

#[cfg(test)]
mod tests;
