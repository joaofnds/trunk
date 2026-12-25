//! How long a try at connecting to a machine may take, and how long a link to one
//! may carry nothing.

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

/// How long after a try at connecting began its grace runs out, and it has had its time.
struct Allowed {
    grace: Duration,
    time: Duration,
}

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

/// What ends a link as a close does: what was waiting for its server's output
/// finds it ended. A link that is over ignores it.
pub type Cut = Box<dyn FnOnce() + Send>;

/// Whether anything arrived on a link since this was last asked.
#[derive(Clone, Default)]
pub struct Heard(Arc<AtomicBool>);

impl Heard {
    /// Something arrived on the link.
    pub(crate) fn something(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether anything arrived since this was last asked.
    pub(super) fn since_asked(&self) -> bool {
        self.0.swap(false, Ordering::SeqCst)
    }
}

/// A link to a machine that is listened to while it lasts.
pub struct Listened {
    /// How often its server says it beats.
    pub beat: Duration,
    pub heard: Heard,
    pub cut: Cut,
    /// Its other end goes once the link is over, and nothing listens from then on.
    pub over: mpsc::Receiver<Infallible>,
}

/// The beats in a row a link has carried nothing for.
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

/// What tells each try at connecting that its grace has run out, and gives it up
/// once it has had its time, and what cuts a link that carries nothing for too
/// long.
pub struct Deadline {
    began: Box<dyn Fn(Timed) + Send + Sync>,
    listened: Box<dyn Fn(Listened) + Send + Sync>,
}

impl Deadline {
    /// Each try is out of grace `GRACE_FOR_A_TRY` of the machine's clock after it
    /// began, and is given up `TIME_FOR_A_TRY` after it began. A link is cut once
    /// `SILENT_BEATS` of its server's beats in a row went by on the machine's clock
    /// with nothing arriving.
    #[must_use]
    pub(crate) fn by_the_clock() -> Self {
        Self::after(Allowed {
            grace: GRACE_FOR_A_TRY,
            time: TIME_FOR_A_TRY,
        })
        .and_silence_told_by(listen_by_the_clock)
    }

    /// Each try is out of grace `grace` of the machine's clock after it began, and
    /// is given up `time` after it began.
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

    /// `listened` is handed each link as it begins to carry the server's messages,
    /// and cuts it when it has carried nothing for too long.
    #[must_use]
    pub fn and_silence_told_by(self, listened: impl Fn(Listened) + Send + Sync + 'static) -> Self {
        Self {
            listened: Box::new(listened),
            ..self
        }
    }

    /// A try began. `timed` is called as its time passes, and a try that is over
    /// by then ignores the call.
    pub(super) fn begins(&self, timed: Timed) {
        (self.began)(timed);
    }

    /// A link began to carry its server's messages.
    pub(super) fn listens(&self, listened: Listened) {
        (self.listened)(listened);
    }
}

/// Cut `listened` once `SILENT_BEATS` of its beats in a row went by on the
/// machine's clock with nothing arriving, and stop listening once it is over.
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
