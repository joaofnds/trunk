use std::time::{Duration, Instant};

/// The refinement budget one file shares across all its hunks.
///
/// A file whose budget runs out finishes with plain coloring on the remaining runs
/// rather than arriving seconds late: runs bound their own cost per run, so without a
/// shared budget a many-run file stacks them into seconds.
pub(crate) const WORD_DIFF_BUDGET: Duration = Duration::from_millis(500);

/// When refining a file's words has to stop.
pub struct WordDiffDeadline(Instant);

impl WordDiffDeadline {
    /// The deadline of a file whose refinement starts now.
    #[must_use]
    pub fn for_a_file() -> Self {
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
