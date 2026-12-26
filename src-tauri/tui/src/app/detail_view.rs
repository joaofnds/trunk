use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;

use super::Motion;
use super::motion::{Place, View};
use super::shown::{ReadAt, Shown};
use crate::detail::{Changeset, Detail, Listed, Selection};

#[derive(Default)]
pub struct DetailView {
    shown: Option<Shown<Selection, Detail>>,
    file: usize,
    /// Of the lines the detail is drawn as, where the selected file has one.
    view: View,
}

impl DetailView {
    #[must_use]
    pub fn read(&self) -> Option<&Result<Detail, TrunkError>> {
        self.shown.as_ref().map(|shown| &shown.read)
    }

    #[must_use]
    pub fn files(&self) -> Vec<Listed<'_>> {
        match self.read() {
            Some(Ok(detail)) => detail.files(),
            Some(Err(_)) | None => Vec::new(),
        }
    }

    #[must_use]
    pub const fn file(&self) -> usize {
        self.file
    }

    #[must_use]
    pub const fn offset(&self) -> usize {
        self.view.offset()
    }

    /// Scrolls to `line`, the one that lists the selected file, or to the top without one.
    pub(crate) const fn show_selection(&mut self, line: Option<usize>, height: usize) {
        match line {
            Some(line) => {
                self.view.select(line);
                self.view.show_selection(height);
            }
            None => self.view = View::of(0),
        }
    }

    #[must_use]
    pub fn selected(&self) -> Option<Listed<'_>> {
        self.files().into_iter().nth(self.file)
    }

    pub(super) fn selected_change(&self) -> Option<(Changeset, GitPath)> {
        let listed = self.selected()?;

        Some((listed.changeset, listed.file.path.clone()))
    }

    pub(super) fn holds(&self, selection: &Selection, now: &ReadAt) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|shown| shown.answers(selection, now))
    }

    pub(super) fn show(
        &mut self,
        selection: Selection,
        at: ReadAt,
        read: Result<Detail, TrunkError>,
    ) -> bool {
        let same_row = self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.of == selection);
        let selected = self.selected_change();

        self.shown = Some(Shown {
            of: selection,
            at,
            read,
        });

        if !same_row {
            self.view = View::default();
            self.file = 0;
            return false;
        }

        let Some((changeset, path)) = selected else {
            return true;
        };

        let files = self.files();
        let last = files.len().saturating_sub(1);
        let kept = files
            .iter()
            .position(|listed| listed.changeset == changeset && listed.file.path == path);
        self.file = kept.unwrap_or_else(|| self.file.min(last));

        kept.is_some()
    }

    pub(super) fn move_by(&mut self, motion: Motion, page: usize) {
        self.file = Place {
            index: self.file,
            count: self.files().len(),
        }
        .moved(motion, page);
        if self.file == 0 {
            self.view = View::default();
        }
    }
}
