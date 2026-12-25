use std::time::{Duration, Instant};

/// One budget across a file's hunks: runs bound their own cost, so without it a
/// many-run file stacks them into seconds.
pub(crate) const WORD_DIFF_BUDGET: Duration = Duration::from_millis(500);

type Now<'c> = &'c dyn Fn() -> Instant;

/// What is left of the time one file's word diffs may take. Only what runs inside
/// [`Self::spend`] counts, so slow highlighting around a diff does not starve the next.
pub(crate) struct WordDiffBudget<'c> {
    now: Now<'c>,
    remaining: Duration,
}

impl WordDiffBudget<'static> {
    #[must_use]
    #[expect(clippy::disallowed_methods, reason = "this is the real clock")]
    pub(crate) const fn for_a_file() -> Self {
        Self::timed_by(&Instant::now)
    }
}

impl<'c> WordDiffBudget<'c> {
    #[must_use]
    pub(crate) const fn timed_by(now: Now<'c>) -> Self {
        Self {
            now,
            remaining: WORD_DIFF_BUDGET,
        }
    }

    pub(crate) fn spend<T>(&mut self, diff: impl FnOnce(&WordDiffDeadline<'c>) -> T) -> T {
        let started = (self.now)();
        let result = diff(&WordDiffDeadline {
            now: self.now,
            at: started + self.remaining,
        });
        self.remaining = self
            .remaining
            .saturating_sub((self.now)().duration_since(started));

        result
    }
}

pub(crate) struct WordDiffDeadline<'c> {
    now: Now<'c>,
    at: Instant,
}

impl WordDiffDeadline<'_> {
    pub(super) const fn instant(&self) -> Instant {
        self.at
    }

    pub(crate) fn is_past(&self) -> bool {
        (self.now)() >= self.at
    }
}

#[cfg(test)]
pub(crate) mod tests;
