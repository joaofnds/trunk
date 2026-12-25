//! The graph pane: the history as last read, and which of its rows is selected.

use trunk_git::commit_id::CommitId;
use trunk_git::search::{CommitText, Query};
use trunk_git::types::GraphCommit;

use super::Motion;
use super::motion::{Direction, Place, View};
use crate::detail::Selection;
use crate::rails::{self, Cell};
use crate::rows;

/// One line of the graph: the WIP row, or a commit.
#[derive(Debug, Clone, Copy)]
pub enum Row<'a> {
    Wip,
    Commit(&'a GraphCommit),
}

pub struct Graph {
    commits: Vec<GraphCommit>,
    worktree_dirty: bool,
    /// Drawn from `commits`, so whatever replaces them draws it again.
    rails: Vec<Vec<Cell>>,
    row: usize,
    /// The first row shown, kept between frames so the view scrolls only as far as the
    /// selection needs.
    pub offset: usize,
}

impl Graph {
    pub(super) fn of(commits: Vec<GraphCommit>, worktree_dirty: bool) -> Self {
        Self {
            rails: rails::rasterize(&rows::nodes(&commits, worktree_dirty)),
            commits,
            worktree_dirty,
            row: 0,
            offset: 0,
        }
    }

    #[must_use]
    pub const fn commit_count(&self) -> usize {
        self.commits.len()
    }

    /// The cells the rails take across every row.
    #[must_use]
    pub fn rails_width(&self) -> usize {
        self.rails.first().map_or(0, Vec::len)
    }

    /// The rail cells of row `index`.
    #[must_use]
    pub fn rails(&self, index: usize) -> &[Cell] {
        &self.rails[index]
    }

    #[must_use]
    pub const fn row_count(&self) -> usize {
        self.commits.len() + self.first_commit_row()
    }

    #[must_use]
    pub fn row_at(&self, index: usize) -> Row<'_> {
        index
            .checked_sub(self.first_commit_row())
            .map_or(Row::Wip, |commit| Row::Commit(&self.commits[commit]))
    }

    /// The index of the selected row.
    #[must_use]
    pub const fn row(&self) -> usize {
        self.row
    }

    /// What the selected row stands for, when the graph has any row.
    pub(super) fn selected(&self) -> Option<Selection> {
        if self.row >= self.row_count() {
            return None;
        }

        Some(match self.row_at(self.row) {
            Row::Wip => Selection::Wip,
            Row::Commit(commit) => Selection::Commit(commit.oid),
        })
    }

    /// Takes the history as it is now, keeping the selected commit selected while the
    /// history holds it, and else the same place among the commits.
    pub(super) fn reload(&mut self, commits: Vec<GraphCommit>, worktree_dirty: bool) {
        let selected = self.selected();
        let view = View {
            offset: self.offset,
            selected: self.row,
        };
        let place_among_commits = self.row.saturating_sub(self.first_commit_row());

        *self = Self::of(commits, worktree_dirty);

        let last_row = self.row_count().saturating_sub(1);
        let same_place = place_among_commits + self.first_commit_row();
        self.row = selected
            .and_then(|selection| self.row_of(&selection))
            .unwrap_or_else(|| same_place.min(last_row));
        self.offset = view.offset_with_selection_at(self.row);
    }

    const fn place(&self) -> Place {
        Place {
            index: self.row,
            count: self.row_count(),
        }
    }

    pub(super) fn move_by(&mut self, motion: Motion, page: usize) {
        self.row = self.place().moved(motion, page);
    }

    /// Selects the commit `oid`, and says whether the history holds it.
    pub(super) fn select_commit(&mut self, oid: CommitId) -> bool {
        let Some(row) = self.commit_row(oid) else {
            return false;
        };

        self.row = row;
        true
    }

    /// Selects the first row `query` matches in `direction` from the selection, wrapping
    /// round at either end of the graph and ending at the selection itself, and says
    /// whether there is one.
    pub(super) fn select_match(&mut self, query: &Query, direction: Direction) -> bool {
        let place = self.place();
        let found = (1..=place.count)
            .map(|steps| place.wrapping(direction, steps))
            .find(|&row| {
                matches!(self.row_at(row), Row::Commit(commit)
                    if !query.matches(&CommitText::from(commit)).is_empty())
            });
        let Some(row) = found else {
            return false;
        };

        self.row = row;
        true
    }

    /// The row standing for `selection`, when the history holds it.
    fn row_of(&self, selection: &Selection) -> Option<usize> {
        match selection {
            Selection::Wip => self.worktree_dirty.then_some(0),
            Selection::Commit(oid) => self.commit_row(*oid),
        }
    }

    fn commit_row(&self, oid: CommitId) -> Option<usize> {
        self.commits
            .iter()
            .position(|commit| commit.oid == oid)
            .map(|index| index + self.first_commit_row())
    }

    /// The row of the newest commit, below the WIP row when there is one.
    const fn first_commit_row(&self) -> usize {
        if self.worktree_dirty { 1 } else { 0 }
    }
}
