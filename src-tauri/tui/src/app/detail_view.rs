use trunk_git::error::TrunkError;

use super::Motion;
use super::motion::Place;
use super::shown::Shown;
use crate::detail::{Changeset, Detail, Listed, RepoPath, Selection};

#[derive(Default)]
pub struct DetailView {
    shown: Option<Shown<Selection, Detail>>,
    file: usize,
    pub offset: usize,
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
    pub fn selected(&self) -> Option<Listed<'_>> {
        self.files().into_iter().nth(self.file)
    }

    pub(super) fn selected_change(&self) -> Option<(Changeset, RepoPath)> {
        let listed = self.selected()?;

        Some((listed.changeset, listed.file.path.clone()))
    }

    pub(super) fn holds(&self, selection: &Selection, revision: u64) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|shown| shown.answers(selection, revision))
    }

    pub(super) fn show(
        &mut self,
        selection: Selection,
        revision: u64,
        read: Result<Detail, TrunkError>,
    ) -> bool {
        let same_row = self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.of == selection);
        let selected = self.selected_change();

        self.shown = Some(Shown {
            of: selection,
            revision,
            read,
        });

        if !same_row {
            self.offset = 0;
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
            self.offset = 0;
        }
    }
}
