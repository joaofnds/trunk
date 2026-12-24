use std::time::{Duration, Instant};

/// One budget across a file's hunks: runs bound their own cost, so without it a
/// many-run file stacks them into seconds.
pub(crate) const WORD_DIFF_BUDGET: Duration = Duration::from_millis(500);

pub(crate) struct WordDiffDeadline(Instant);

impl WordDiffDeadline {
    #[must_use]
    pub(crate) fn for_a_file() -> Self {
        Self::at(Instant::now() + WORD_DIFF_BUDGET)
    }

    pub(crate) const fn at(instant: Instant) -> Self {
        Self(instant)
    }

    pub(super) const fn instant(&self) -> Instant {
        self.0
    }

    pub(crate) fn is_past(&self) -> bool {
        Instant::now() >= self.0
    }
}
