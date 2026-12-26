#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Up,
    Down,
    Top,
    Bottom,
    PageUp,
    PageDown,
}

#[derive(Clone, Copy)]
pub(super) enum Direction {
    Forward,
    Backward,
}

#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) index: usize,
    pub(super) count: usize,
}

impl Place {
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

    pub(super) const fn wrapping(self, direction: Direction, steps: usize) -> usize {
        match direction {
            Direction::Forward => (self.index + steps) % self.count,
            Direction::Backward => (self.index + self.count - steps) % self.count,
        }
    }

    pub(super) fn beside(self, direction: Direction) -> usize {
        match direction {
            Direction::Forward => (self.index + 1).min(self.count - 1),
            Direction::Backward => self.index.saturating_sub(1),
        }
    }
}

pub(super) const fn half(page: usize) -> usize {
    if page > 1 { page / 2 } else { 1 }
}

/// The row a pane has selected and the first one it shows.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct View {
    offset: usize,
    selected: usize,
}

impl View {
    pub(super) const fn of(selected: usize) -> Self {
        Self {
            offset: 0,
            selected,
        }
    }

    pub(super) const fn starting_at(selected: usize) -> Self {
        Self {
            offset: selected,
            selected,
        }
    }

    pub(super) const fn offset(self) -> usize {
        self.offset
    }

    pub(super) const fn selected(self) -> usize {
        self.selected
    }

    pub(super) const fn select(&mut self, row: usize) {
        self.selected = row;
    }

    /// Follows its selection to the `row` a reload moved it to. A view at its top stays
    /// there, so what arrives above shows; a scrolled one keeps the selection on its line.
    pub(super) const fn follow_selection_to(&mut self, row: usize) {
        if self.offset > 0 {
            let line = self.selected.saturating_sub(self.offset);
            self.offset = row.saturating_sub(line);
        }

        self.selected = row;
    }

    pub(super) fn scroll_back_to(&mut self, offset: usize) {
        self.offset = self.offset.min(offset);
    }

    pub(super) const fn show_selection(&mut self, height: usize) {
        if self.selected < self.offset {
            self.offset = self.selected;
        } else if height > 0 && self.selected >= self.offset + height {
            self.offset = self.selected + 1 - height;
        }
    }
}
