//! The diff shown in the graph's place: the file's diff as last read, and the line the
//! cursor is on.

use trunk_git::error::TrunkError;

use super::Motion;
use super::motion::{Direction, Place};
use super::shown::Shown;
use crate::detail::{Changeset, RepoPath};
use crate::diff::FileDiff;

#[derive(Default)]
pub struct DiffView {
    /// The diff last read, for the changes and file path it was read for.
    shown: Option<Shown<(Changeset, RepoPath), FileDiff>>,
    row: usize,
    /// The first line shown, kept between frames so the view scrolls only as far as the
    /// cursor needs. Drawing clamps it so the last screenful stays full.
    pub offset: usize,
}

impl DiffView {
    /// The diff last shown, or the error that reading it failed with.
    #[must_use]
    pub fn read(&self) -> Option<&Result<FileDiff, TrunkError>> {
        self.shown.as_ref().map(|shown| &shown.read)
    }

    /// The line the cursor is on.
    #[must_use]
    pub const fn row(&self) -> usize {
        self.row
    }

    /// The diff of `change`, once it is read.
    pub(super) fn of(&self, change: &(Changeset, RepoPath)) -> Option<&FileDiff> {
        let shown = self.shown.as_ref().filter(|shown| shown.of == *change)?;

        shown.read.as_ref().ok()
    }

    pub(super) fn holds(&self, change: &(Changeset, RepoPath), revision: u64) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|shown| shown.answers(change, revision))
    }

    /// Shows `read` as the diff of `change`. Another file's diff shows from its first
    /// line; the same file's, read again, keeps the cursor and the scroll, the cursor on
    /// its last line should the diff have grown shorter.
    pub(super) fn show(
        &mut self,
        change: (Changeset, RepoPath),
        revision: u64,
        read: Result<FileDiff, TrunkError>,
    ) {
        if self.shown.as_ref().is_none_or(|shown| shown.of != change) {
            self.row = 0;
            self.offset = 0;
        }
        let rows = read.as_ref().map_or(0, FileDiff::rows);
        self.row = self.row.min(rows.saturating_sub(1));

        self.shown = Some(Shown {
            of: change,
            revision,
            read,
        });
    }

    /// Moves the cursor through the diff of `change`.
    pub(super) fn move_by(&mut self, change: &(Changeset, RepoPath), motion: Motion, page: usize) {
        let place = Place {
            index: self.row,
            count: self.of(change).map_or(0, FileDiff::rows),
        };
        self.row = place.moved(motion, page);
    }

    /// Puts the cursor on the header of the next hunk of `change` in `direction`, scrolled
    /// to the top of the view. Going back from inside a hunk, that is its own header.
    pub(super) fn select_hunk(&mut self, change: &(Changeset, RepoPath), direction: Direction) {
        let Some(diff) = self.of(change) else {
            return;
        };
        let mut starts = diff.hunk_starts().into_iter();
        let start = match direction {
            Direction::Forward => starts.find(|&start| start > self.row),
            Direction::Backward => starts.rfind(|&start| start < self.row),
        };

        if let Some(start) = start {
            self.row = start;
            self.offset = start;
        }
    }
}
