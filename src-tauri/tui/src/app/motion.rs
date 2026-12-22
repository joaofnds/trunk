//! How a selection moves through the rows of a pane, and through the panes.

/// A move of a pane's selection, which stops at either end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Up,
    Down,
    Top,
    Bottom,
    PageUp,
    PageDown,
}

impl Motion {
    /// Where this move takes the selection at `current` among `len` rows, where a page is
    /// `page` rows.
    pub(super) fn target(self, current: usize, len: usize, page: usize) -> usize {
        let last = len.saturating_sub(1);

        match self {
            Self::Up => current.saturating_sub(1),
            Self::Down => (current + 1).min(last),
            Self::Top => 0,
            Self::Bottom => last,
            Self::PageUp => current.saturating_sub(page),
            Self::PageDown => (current + page).min(last),
        }
    }
}

/// A way through rows or panes: forward is down the graph and right across the panes.
#[derive(Clone, Copy)]
pub(super) enum Direction {
    Forward,
    Backward,
}

impl Direction {
    /// The position `steps` from `from` this way among `len`, wrapping round at either end.
    pub(super) const fn wrapping(self, from: usize, steps: usize, len: usize) -> usize {
        match self {
            Self::Forward => (from + steps) % len,
            Self::Backward => (from + len - steps) % len,
        }
    }

    /// The position one step from `from` this way among `len`, staying put at either end.
    pub(super) fn stopping(self, from: usize, len: usize) -> usize {
        match self {
            Self::Forward => (from + 1).min(len - 1),
            Self::Backward => from.saturating_sub(1),
        }
    }
}

/// Half of `page`, and at least one row.
pub(super) const fn half(page: usize) -> usize {
    if page > 1 { page / 2 } else { 1 }
}

/// Where a view that started at `offset` starts once a reload moved its selection from
/// row `before` to row `after`. A view at its top stays there, so what arrives above
/// shows; a scrolled one keeps the selection on its line.
pub(super) const fn kept_offset(offset: usize, before: usize, after: usize) -> usize {
    if offset == 0 {
        return 0;
    }

    after.saturating_sub(before.saturating_sub(offset))
}
