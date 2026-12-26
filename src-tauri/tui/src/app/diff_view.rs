use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;

use super::Motion;
use super::motion::{Direction, Place, View};
use super::shown::{ReadAt, Shown};
use crate::detail::Changeset;
use crate::diff::FileDiff;

#[derive(Default)]
pub struct DiffView {
    shown: Option<Shown<(Changeset, GitPath), FileDiff>>,
    view: View,
}

impl DiffView {
    #[must_use]
    pub fn read(&self) -> Option<&Result<FileDiff, TrunkError>> {
        self.shown.as_ref().map(|shown| &shown.read)
    }

    #[must_use]
    pub const fn row(&self) -> usize {
        self.view.selected()
    }

    #[must_use]
    pub const fn offset(&self) -> usize {
        self.view.offset()
    }

    /// Scrolls back over the lines a diff read again no longer has.
    pub(crate) fn show_selection(&mut self, height: usize) {
        let rows = match self.read() {
            Some(Ok(diff)) => diff.rows(),
            Some(Err(_)) | None => 0,
        };

        self.view.scroll_back_to(rows.saturating_sub(height));
        self.view.show_selection(height);
    }

    pub(super) fn of(&self, change: &(Changeset, GitPath)) -> Option<&FileDiff> {
        let shown = self.shown.as_ref().filter(|shown| shown.of == *change)?;

        shown.read.as_ref().ok()
    }

    pub(super) fn holds(&self, change: &(Changeset, GitPath), now: &ReadAt) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|shown| shown.answers(change, now))
    }

    pub(super) fn show(
        &mut self,
        change: (Changeset, GitPath),
        at: ReadAt,
        read: Result<FileDiff, TrunkError>,
    ) {
        if self.shown.as_ref().is_none_or(|shown| shown.of != change) {
            self.view = View::default();
        }
        let rows = read.as_ref().map_or(0, FileDiff::rows);
        self.view.select(self.row().min(rows.saturating_sub(1)));

        self.shown = Some(Shown {
            of: change,
            at,
            read,
        });
    }

    pub(super) fn move_by(&mut self, change: &(Changeset, GitPath), motion: Motion, page: usize) {
        let place = Place {
            index: self.row(),
            count: self.of(change).map_or(0, FileDiff::rows),
        };
        self.view.select(place.moved(motion, page));
    }

    pub(super) fn select_hunk(&mut self, change: &(Changeset, GitPath), direction: Direction) {
        let Some(diff) = self.of(change) else {
            return;
        };

        let mut starts = diff.hunk_starts().into_iter();
        let start = match direction {
            Direction::Forward => starts.find(|&start| start > self.row()),
            Direction::Backward => starts.rfind(|&start| start < self.row()),
        };

        if let Some(start) = start {
            self.view = View::starting_at(start);
        }
    }
}
