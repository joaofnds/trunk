use std::ops::Range;

use git2::{DiffOptions, Patch};

/// Lines count from 1. A version that holds no line of the run has an empty range, at the
/// line the run sits before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedRun {
    pub old_lines: Range<u32>,
    pub new_lines: Range<u32>,
}

impl ChangedRun {
    pub(crate) fn between(
        old: &[u8],
        new: &[u8],
        mut options: DiffOptions,
    ) -> Result<Vec<Self>, git2::Error> {
        options.context_lines(0).interhunk_lines(0).force_text(true);

        Self::all_in(&Patch::from_buffers(
            old,
            None,
            new,
            None,
            Some(&mut options),
        )?)
    }

    /// A `patch` made with context lines joins runs into one hunk, so this takes one made
    /// with none.
    ///
    /// # Errors
    ///
    /// Returns libgit2's error when a hunk will not read.
    pub fn all_in(patch: &Patch<'_>) -> Result<Vec<Self>, git2::Error> {
        (0..patch.num_hunks())
            .map(|index| {
                let (hunk, _) = patch.hunk(index)?;
                let old = ReportedLines {
                    start: hunk.old_start(),
                    count: hunk.old_lines(),
                };
                let new = ReportedLines {
                    start: hunk.new_start(),
                    count: hunk.new_lines(),
                };

                Ok(Self {
                    old_lines: old.range(),
                    new_lines: new.range(),
                })
            })
            .collect()
    }
}

pub(crate) struct ReportedLines {
    pub(crate) start: u32,
    pub(crate) count: u32,
}

impl ReportedLines {
    /// libgit2 starts a hunk that holds no line of a version at the line before it.
    pub(crate) const fn range(&self) -> Range<u32> {
        let first = if self.count == 0 {
            self.start + 1
        } else {
            self.start
        };

        first..first + self.count
    }
}
