use crate::line_origin::Hunk;

/// One diff's hunks, in the order they sit in the new text, with the lines
/// removed and added before each, so a line or position finds its hunk by binary
/// search and a large file walks in time near linear in its hunks.
pub(super) struct IndexedDiff {
    pub(super) hunks: Vec<Hunk>,
    /// The lines removed and added by the hunks before each, and by all of them
    /// last.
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

    /// The hunk that adds new line `line`.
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

    /// The old line or position of a new line or position no hunk adds or
    /// touches.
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

/// The first position a hunk touches: the one before its added lines, or the one
/// where it removed lines and added none.
const fn first_touched(hunk: &Hunk) -> u32 {
    if hunk.new_lines == 0 {
        hunk.new_start
    } else {
        hunk.new_start - 1
    }
}

/// The last position a hunk touches: the one before its last added line, or the one
/// where it removed lines and added none.
const fn last_touched(hunk: &Hunk) -> u32 {
    if hunk.new_lines == 0 {
        hunk.new_start
    } else {
        hunk.new_start + hunk.new_lines - 1
    }
}

#[cfg(test)]
mod tests;
