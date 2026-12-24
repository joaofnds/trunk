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

/// A way through rows or panes: forward is down the graph and right across the panes.
#[derive(Clone, Copy)]
pub(super) enum Direction {
    Forward,
    Backward,
}

/// A selection's place in a list: the item at `index` of `count`.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) index: usize,
    pub(super) count: usize,
}

impl Place {
    /// Where `motion` takes the selection, where a page is `page` rows.
    pub(super) fn moved(self, motion: Motion, page: usize) -> usize {
        let last = self.count.saturating_sub(1);

        match motion {
            Motion::Up => self.index.saturating_sub(1),
            Motion::Down => (self.index + 1).min(last),
            Motion::Top => 0,
            Motion::Bottom => last,
            Motion::PageUp => self.index.saturating_sub(page),
            Motion::PageDown => (self.index + page).min(last),
        }
    }

    /// The place `steps` away in `direction`, wrapping round at either end.
    pub(super) const fn wrapping(self, direction: Direction, steps: usize) -> usize {
        match direction {
            Direction::Forward => (self.index + steps) % self.count,
            Direction::Backward => (self.index + self.count - steps) % self.count,
        }
    }

    /// The place one step away in `direction`, staying put at either end.
    pub(super) fn beside(self, direction: Direction) -> usize {
        match direction {
            Direction::Forward => (self.index + 1).min(self.count - 1),
            Direction::Backward => self.index.saturating_sub(1),
        }
    }
}

/// Half of `page`, and at least one row.
pub(super) const fn half(page: usize) -> usize {
    if page > 1 { page / 2 } else { 1 }
}

/// How far a view is scrolled, and the row selected in it.
#[derive(Clone, Copy)]
pub struct View {
    pub offset: usize,
    pub selected: usize,
}

impl View {
    /// Where the view starts so that its selection shows in `height` rows, moved no
    /// further than that needs.
    #[must_use]
    pub const fn offset_showing_selection(self, height: usize) -> usize {
        if self.selected < self.offset {
            self.selected
        } else if height > 0 && self.selected >= self.offset + height {
            self.selected + 1 - height
        } else {
            self.offset
        }
    }

    /// Where the view starts once a reload moved its selection to `row`. A view at its
    /// top stays there, so what arrives above shows; a scrolled one keeps the selection on
    /// its line.
    pub(super) const fn offset_with_selection_at(self, row: usize) -> usize {
        if self.offset == 0 {
            return 0;
        }

        row.saturating_sub(self.selected.saturating_sub(self.offset))
    }
}
