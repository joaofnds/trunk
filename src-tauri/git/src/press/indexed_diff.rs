use std::ops::Range;

use crate::changed_run::ChangedRun;

pub(super) struct IndexedDiff {
    pub(super) runs: Vec<ChangedRun>,
    before: Vec<(u32, u32)>,
}

impl IndexedDiff {
    pub(super) fn new(runs: Vec<ChangedRun>) -> Self {
        let mut before = Vec::with_capacity(runs.len() + 1);
        let mut totals = (0, 0);
        before.push(totals);
        for run in &runs {
            totals.0 += count(&run.old_lines);
            totals.1 += count(&run.new_lines);
            before.push(totals);
        }

        Self { runs, before }
    }

    pub(super) fn adding(&self, line: u32) -> Option<usize> {
        let from = self.runs.partition_point(|run| run.new_lines.end <= line);
        self.runs[from..]
            .iter()
            .take_while(|run| run.new_lines.start <= line)
            .position(|run| run.new_lines.contains(&line))
            .map(|at| from + at)
    }

    /// The run at new position `position`: inside or at either edge of its added
    /// lines, or where it removed lines and added none.
    pub(super) fn touching(&self, position: u32) -> Option<usize> {
        let from = self
            .runs
            .partition_point(|run| run.new_lines.end - 1 < position);
        self.runs[from..]
            .iter()
            .take_while(|run| run.new_lines.start - 1 <= position)
            .position(|run| position < run.new_lines.end)
            .map(|at| from + at)
    }

    pub(super) fn old_of(&self, new: u32) -> u32 {
        let before = self.runs.partition_point(|run| run.new_lines.end <= new);
        let (removed, added) = self.before[before];
        new - added + removed
    }
}

const fn count(lines: &Range<u32>) -> u32 {
    lines.end - lines.start
}

#[cfg(test)]
mod tests;
