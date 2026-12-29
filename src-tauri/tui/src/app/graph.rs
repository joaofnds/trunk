use trunk_git::commit_id::CommitId;
use trunk_git::graph_layout::GraphCommit;
use trunk_git::search::{CommitText, Query};

use super::Motion;
use super::motion::{Direction, Place, View};
use crate::detail::Selection;
use crate::rails::{self, Cell};
use crate::rows;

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
    view: View,
}

impl Graph {
    pub(super) fn of(commits: Vec<GraphCommit>, worktree_dirty: bool) -> Self {
        let nodes = if worktree_dirty {
            rows::nodes_below_wip(&commits)
        } else {
            rows::nodes(&commits)
        };

        Self {
            rails: rails::rasterize(&nodes),
            commits,
            worktree_dirty,
            view: View::default(),
        }
    }

    #[must_use]
    pub const fn commit_count(&self) -> usize {
        self.commits.len()
    }

    #[must_use]
    pub fn rails_width(&self) -> usize {
        self.rails.first().map_or(0, Vec::len)
    }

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

    #[must_use]
    pub const fn row(&self) -> usize {
        self.view.selected()
    }

    #[must_use]
    pub const fn offset(&self) -> usize {
        self.view.offset()
    }

    pub(crate) const fn show_selection(&mut self, height: usize) {
        self.view.show_selection(height);
    }

    pub(super) fn selected(&self) -> Option<Selection> {
        if self.row() >= self.row_count() {
            return None;
        }

        Some(match self.row_at(self.row()) {
            Row::Wip => Selection::Wip,
            Row::Commit(commit) => Selection::Commit(commit.oid),
        })
    }

    pub(super) fn selected_parents(&self) -> Option<&[CommitId]> {
        let commit = self.row().checked_sub(self.first_commit_row())?;

        self.commits
            .get(commit)
            .map(|commit| commit.parent_oids.as_slice())
    }

    pub(super) fn reload(&mut self, commits: Vec<GraphCommit>, worktree_dirty: bool) {
        let selected = self.selected();
        let mut view = self.view;
        let place_among_commits = self.row().saturating_sub(self.first_commit_row());

        *self = Self::of(commits, worktree_dirty);

        let last_row = self.row_count().saturating_sub(1);
        let same_place = place_among_commits + self.first_commit_row();
        let row = selected
            .and_then(|selection| self.row_of(&selection))
            .unwrap_or_else(|| same_place.min(last_row));
        view.follow_selection_to(row);
        self.view = view;
    }

    pub(super) fn move_by(&mut self, motion: Motion, page: usize) {
        self.view.select(self.place().moved(motion, page));
    }

    const fn place(&self) -> Place {
        Place {
            index: self.row(),
            count: self.row_count(),
        }
    }

    pub(super) fn select_commit(&mut self, oid: CommitId) -> bool {
        let Some(row) = self.commit_row(oid) else {
            return false;
        };

        self.view.select(row);

        true
    }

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

        self.view.select(row);

        true
    }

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

    const fn first_commit_row(&self) -> usize {
        if self.worktree_dirty { 1 } else { 0 }
    }
}
