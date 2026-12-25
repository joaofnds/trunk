use super::motion::{Direction, Place};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    Graph,
    Detail,
    Diff,
}

/// The focus is always on a pane that is shown.
#[derive(Debug, Clone, Copy)]
pub(super) struct Panes {
    focus: Focus,
    sidebar: bool,
    detail: bool,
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

    pub(super) fn focus_next(&mut self, direction: Direction) {
        let panes = self.shown_panes();

        self.focus = panes[self.place_among(&panes).wrapping(direction, 1)];
    }

    pub(super) fn focus_beside(&mut self, direction: Direction) {
        let panes = self.shown_panes();

        self.focus = panes[self.place_among(&panes).beside(direction)];
    }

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

    fn place_among(self, panes: &[Focus]) -> Place {
        Place {
            index: panes
                .iter()
                .position(|&pane| pane == self.focus)
                .unwrap_or(0),
            count: panes.len(),
        }
    }

    const fn centre(self) -> Focus {
        if self.diff { Focus::Diff } else { Focus::Graph }
    }
}
