use crate::line_origin::Hunk;

pub(super) struct IndexedDiff {
    pub(super) hunks: Vec<Hunk>,
    before: Vec<(u32, u32)>,
}

impl IndexedDiff {
    pub(super) fn new(hunks: Vec<Hunk>) -> Self {
        let mut before = Vec::with_capacity(hunks.len() + 1);
        let mut totals = (0, 0);
        before.push(totals);
        for hunk in &hunks {
            totals = (totals.0 + hunk.old_lines, totals.1 + hunk.new_lines);
            before.push(totals);
        }
        Self { hunks, before }
    }

    pub(super) fn adding(&self, line: u32) -> Option<usize> {
        let from = self
            .hunks
            .partition_point(|hunk| hunk.new_start + hunk.new_lines <= line);
        self.hunks[from..]
            .iter()
            .take_while(|hunk| hunk.new_start <= line)
            .position(|hunk| hunk.new_lines > 0 && line < hunk.new_start + hunk.new_lines)
            .map(|at| from + at)
    }

    /// The hunk at new position `position`: inside or at either edge of its added
    /// lines, or where it removed lines and added none.
    pub(super) fn touching(&self, position: u32) -> Option<usize> {
        let from = self
            .hunks
            .partition_point(|hunk| last_touched(hunk) < position);
        self.hunks[from..]
            .iter()
            .take_while(|hunk| first_touched(hunk) <= position)
            .position(|hunk| first_touched(hunk) <= position && position <= last_touched(hunk))
            .map(|at| from + at)
    }

    pub(super) fn old_of(&self, new: u32) -> u32 {
        let before = self.hunks.partition_point(|hunk| {
            if hunk.new_lines == 0 {
                hunk.new_start < new
            } else {
                hunk.new_start + hunk.new_lines <= new
            }
        });
        let (removed, added) = self.before[before];
        new - added + removed
    }
}

const fn first_touched(hunk: &Hunk) -> u32 {
    if hunk.new_lines == 0 {
        hunk.new_start
    } else {
        hunk.new_start - 1
    }
}

const fn last_touched(hunk: &Hunk) -> u32 {
    if hunk.new_lines == 0 {
        hunk.new_start
    } else {
        hunk.new_start + hunk.new_lines - 1
    }
}

#[cfg(test)]
mod tests;
