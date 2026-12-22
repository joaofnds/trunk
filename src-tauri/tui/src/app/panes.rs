//! Which panes are on screen, and which of them has the focus.

use super::motion::Direction;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    Graph,
    Detail,
    /// The diff of a file in the detail pane, shown in the graph's place.
    Diff,
}

/// The focus is always on a pane that is shown.
#[derive(Debug, Clone, Copy)]
pub(super) struct Panes {
    focus: Focus,
    sidebar: bool,
    detail: bool,
    /// Whether a diff covers the graph.
    diff: bool,
}

impl Panes {
    pub(super) const fn on_the_graph() -> Self {
        Self {
            focus: Focus::Graph,
            sidebar: true,
            detail: true,
            diff: false,
        }
    }

    pub(super) const fn focus(self) -> Focus {
        self.focus
    }

    pub(super) const fn sidebar_shown(self) -> bool {
        self.sidebar
    }

    pub(super) const fn detail_shown(self) -> bool {
        self.detail
    }

    pub(super) const fn diff_shown(self) -> bool {
        self.diff
    }

    pub(super) fn toggle_sidebar(&mut self) {
        self.sidebar = !self.sidebar;
        if !self.sidebar && self.focus == Focus::Sidebar {
            self.focus = self.centre();
        }
    }

    pub(super) fn toggle_detail(&mut self) {
        self.detail = !self.detail;
        if !self.detail && self.focus == Focus::Detail {
            self.focus = self.centre();
        }
    }

    /// Uncovers the graph and focuses it.
    pub(super) const fn enter_graph(&mut self) {
        self.diff = false;
        self.focus = Focus::Graph;
    }

    pub(super) const fn enter_detail(&mut self) {
        self.detail = true;
        self.focus = Focus::Detail;
    }

    pub(super) const fn enter_diff(&mut self) {
        self.diff = true;
        self.focus = Focus::Diff;
    }

    /// Closes the diff, moving the focus when the diff had it to the files, or to the
    /// graph while they are hidden.
    pub(super) const fn close_diff(&mut self) {
        self.diff = false;
        if matches!(self.focus, Focus::Diff) {
            self.focus = if self.detail {
                Focus::Detail
            } else {
                Focus::Graph
            };
        }
    }

    /// Backs out one level, and says whether there was one to back out of.
    pub(super) const fn back(&mut self) -> bool {
        match self.focus {
            Focus::Graph => false,
            Focus::Sidebar => {
                self.focus = self.centre();
                true
            }
            Focus::Diff => {
                self.close_diff();
                true
            }
            Focus::Detail if self.diff => {
                self.close_diff();
                true
            }
            Focus::Detail => {
                self.focus = Focus::Graph;
                true
            }
        }
    }

    /// Focuses the shown pane beside the focused one in `direction`, wrapping round.
    pub(super) fn focus_next(&mut self, direction: Direction) {
        let panes = self.shown_panes();
        let current = self.focused_index(&panes);

        self.focus = panes[direction.wrapping(current, 1, panes.len())];
    }

    /// Focuses the shown pane beside the focused one in `direction`, staying put at
    /// either edge.
    pub(super) fn focus_beside(&mut self, direction: Direction) {
        let panes = self.shown_panes();
        let current = self.focused_index(&panes);

        self.focus = panes[direction.stopping(current, panes.len())];
    }

    /// The panes on screen, left to right.
    fn shown_panes(self) -> Vec<Focus> {
        [
            (Focus::Sidebar, self.sidebar),
            (self.centre(), true),
            (Focus::Detail, self.detail),
        ]
        .into_iter()
        .filter(|&(_, is_shown)| is_shown)
        .map(|(pane, _)| pane)
        .collect()
    }

    fn focused_index(self, panes: &[Focus]) -> usize {
        panes
            .iter()
            .position(|&pane| pane == self.focus)
            .unwrap_or(0)
    }

    /// The pane in the centre: the diff when one is open, else the graph.
    const fn centre(self) -> Focus {
        if self.diff { Focus::Diff } else { Focus::Graph }
    }
}
