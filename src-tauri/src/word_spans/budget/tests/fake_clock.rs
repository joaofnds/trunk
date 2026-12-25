use std::cell::Cell;
use std::time::{Duration, Instant};

/// Runs an hour ahead of the machine's clock, because `similar` compares the deadline it
/// is handed with the machine's clock and would otherwise stop on a stalled machine.
const AHEAD: Duration = Duration::from_hours(1);

/// A clock that moves only when a test says so.
pub(crate) struct FakeClock(Cell<Instant>);

impl FakeClock {
    #[expect(
        clippy::disallowed_methods,
        reason = "`similar` reads the real clock, and this one has to be ahead of it"
    )]
    pub(crate) fn stopped() -> Self {
        Self(Cell::new(Instant::now() + AHEAD))
    }

    pub(crate) fn now(&self) -> Instant {
        self.0.get()
    }

    pub(crate) fn advance(&self, by: Duration) {
        self.0.set(self.now() + by);
    }
}
