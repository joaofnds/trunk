//! How long the listener waits for each thing it bounds, and what says a wait is over.

#[cfg(feature = "test-util")]
use std::sync::Arc;
use std::time::Duration;

use super::TIME_FOR_SESSIONS;

/// How long a connection is given to send its request head.
const TIME_FOR_A_HEAD: Duration = Duration::from_secs(10);

/// How long macOS is given to list its accounts. dscl lists them in about 10 ms.
const TIME_FOR_THE_ACCOUNTS: Duration = Duration::from_secs(5);

/// How long the Tailscale client is given to say how this machine stands. It answers
/// from the daemon beside it, so one that takes longer is stuck.
const TIME_FOR_TAILSCALE: Duration = Duration::from_secs(5);

/// How often a listener looks whether its Trunk was updated, so that one no session
/// runs on starts the new one before a viewer connects and meets a refusal. Each look
/// reads one file's metadata.
const TIME_BETWEEN_LOOKS_FOR_AN_UPDATE: Duration = Duration::from_secs(2);

/// How long the listener waits after it could not take a connection. What stops it,
/// such as no file descriptor left, passes once a session ends rather than at once.
const TIME_BEFORE_A_RETRY: Duration = Duration::from_secs(1);

/// What the listener waits on with a bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Deadline {
    /// A connection's request head.
    Head,
    /// macOS's list of its accounts, read at start and at each upgrade.
    Accounts,
    /// The Tailscale client's status.
    Tailscale,
    /// The sessions told to end once the listener's Trunk was updated.
    Sessions,
    /// The next look whether the listener's Trunk was updated.
    Update,
    /// The next try at taking a connection, after one that failed.
    Retry,
}

impl Deadline {
    const fn duration(self) -> Duration {
        match self {
            Self::Head => TIME_FOR_A_HEAD,
            Self::Accounts => TIME_FOR_THE_ACCOUNTS,
            Self::Tailscale => TIME_FOR_TAILSCALE,
            Self::Sessions => TIME_FOR_SESSIONS,
            Self::Update => TIME_BETWEEN_LOOKS_FOR_AN_UPDATE,
            Self::Retry => TIME_BEFORE_A_RETRY,
        }
    }
}

/// What tells the listener that a wait it bounds has run out.
#[derive(Clone)]
pub(super) struct Deadlines(Source);

#[derive(Clone)]
enum Source {
    Clock,
    #[cfg(feature = "test-util")]
    Input(Arc<told::Told>),
}

impl Deadlines {
    /// Each deadline passes once its time has gone by on the machine's clock.
    #[must_use]
    pub(crate) const fn by_the_clock() -> Self {
        Self(Source::Clock)
    }

    /// The deadlines `TRUNK_SERVE_DEADLINES` in `variable` asks for: told by the
    /// listener's input when it says `input`, and by the clock otherwise.
    #[must_use]
    pub(crate) fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Self {
        #[cfg(feature = "test-util")]
        if variable("TRUNK_SERVE_DEADLINES").as_deref() == Some("input") {
            return Self::told_by_input();
        }
        #[cfg(not(feature = "test-util"))]
        let _ = variable;

        Self::by_the_clock()
    }

    /// Each deadline passes when a test writes its name, `head`, `tailscale`, `sessions`
    /// or `update`, as a line to the listener's standard input. A name written while
    /// nothing waits on that deadline passes the next wait on it. The accounts a
    /// test names are read from a file at once, so their deadline never passes.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub(crate) fn told_by_input() -> Self {
        Self(Source::Input(told::Told::reading(std::io::stdin())))
    }

    /// Returns once `deadline` has passed.
    #[expect(clippy::disallowed_methods, reason = "this is the real wait")]
    pub(super) async fn passed(&self, deadline: Deadline) {
        match &self.0 {
            Source::Clock => tokio::time::sleep(deadline.duration()).await,
            #[cfg(feature = "test-util")]
            Source::Input(told) => told.passed(deadline).await,
        }
    }
}

#[cfg(feature = "test-util")]
mod told;
