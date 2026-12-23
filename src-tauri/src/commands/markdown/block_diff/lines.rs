//! Which source lines of each side changed.

/// A value for each side of the diff, so the two cannot be passed the wrong way
/// round.
pub(super) struct Sides<T> {
    pub(super) before: T,
    pub(super) after: T,
}

#[derive(Clone, Copy)]
pub(super) enum Side {
    Before,
    After,
}

impl<T> Sides<T> {
    pub(super) const fn on(&self, side: Side) -> &T {
        match side {
            Side::Before => &self.before,
            Side::After => &self.after,
        }
    }
}

/// The one line diff of a pair of documents. Both the changed lines and the
/// matched ones are read off it, so they cannot disagree about which are equal.
pub(super) struct LineDiff(Vec<similar::DiffOp>);

impl LineDiff {
    pub(super) fn new(before: &str, after: &str) -> Self {
        Self(similar::TextDiff::from_lines(before, after).ops().to_vec())
    }

    pub(super) fn ignoring_whitespace(before: &str, after: &str) -> Self {
        Self::new(
            &without_line_whitespace(before),
            &without_line_whitespace(after),
        )
    }

    pub(super) fn changed(&self) -> Sides<ChangedLines> {
        let changed = || self.0.iter().filter(|op| !is_equal(op));

        Sides {
            before: changed().flat_map(similar::DiffOp::old_range).collect(),
            after: changed().flat_map(similar::DiffOp::new_range).collect(),
        }
    }

    /// Each pair of lines the diff matched, 1-based, before side first.
    pub(super) fn matched(&self) -> impl Iterator<Item = (u32, u32)> {
        self.0
            .iter()
            .filter(|op| is_equal(op))
            .flat_map(|op| op.old_range().zip(op.new_range()))
            .map(|(before, after)| (line_number(before), line_number(after)))
    }
}

const fn is_equal(op: &similar::DiffOp) -> bool {
    matches!(op, similar::DiffOp::Equal { .. })
}

/// Each line with every whitespace character removed. The lines keep their count,
/// so the diff's indices stay in the original text's coordinates.
fn without_line_whitespace(text: &str) -> String {
    text.lines()
        .map(|line| line.split_whitespace().collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn line_number(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}

/// One side's changed lines, 1-based and in order.
pub(super) struct ChangedLines(Vec<u32>);

impl FromIterator<usize> for ChangedLines {
    /// From 0-based indices in order.
    fn from_iter<I: IntoIterator<Item = usize>>(indices: I) -> Self {
        Self(indices.into_iter().map(line_number).collect())
    }
}

impl ChangedLines {
    pub(super) fn iter(&self) -> impl Iterator<Item = u32> {
        self.0.iter().copied()
    }

    pub(super) fn into_vec(self) -> Vec<u32> {
        self.0
    }

    pub(super) fn touch(&self, start: u32, end: u32) -> bool {
        self.distance(start, end) == 0
    }

    /// How many lines lie from the span to the nearest changed one: 0 inside it, 1
    /// just beside it, as `rowsInContext` in `rendered-rows.ts` counts them.
    /// `u32::MAX` when nothing changed.
    pub(super) fn distance(&self, start: u32, end: u32) -> u32 {
        let next = self.0.partition_point(|&line| line < start);
        let above = next
            .checked_sub(1)
            .map_or(u32::MAX, |at| start - self.0[at]);
        let below = self
            .0
            .get(next)
            .map_or(u32::MAX, |&line| line.saturating_sub(end));

        above.min(below)
    }
}
