use std::path::Path;

use git2::{FileMode, IndexEntry, Oid, Repository};

#[cfg(windows)]
use crate::error::Code;
use crate::error::TrunkError;
use crate::index_entry::index_entry;
use crate::repository::writing_in_memory;
use crate::staging::selected_lines::{SelectedLines, stale_hunk};

/// A file with the chosen lines taken back, as git would store it.
///
/// Neither the file as edited nor as reverted belongs in the user's object database, so
/// both are kept in a handle that writes to memory.
pub(super) struct RevertedFile {
    pub(super) kept_in: Repository,
    #[cfg(windows)]
    edited: Option<IndexEntry>,
    pub(super) entry: IndexEntry,
}

impl RevertedFile {
    /// `edited` is the text git showed, which the file has to hold still.
    pub(super) fn of_edited(
        repo: &Repository,
        path: &Path,
        edited: Oid,
        selected: &SelectedLines,
    ) -> Result<Self, TrunkError> {
        let kept_in = writing_in_memory(repo)?;
        let mut files = kept_in.index()?;
        files.add_path(path)?;
        let file = files
            .get_path(path, 0)
            .filter(|file| file.id == edited)
            .ok_or_else(|| stale_hunk(path.as_os_str().as_encoded_bytes()))?;
        let text = selected.reverted_in(kept_in.find_blob(edited)?.content());
        let entry = index_entry(&file.path, kept_in.blob(&text)?, file.mode);

        Ok(Self {
            kept_in,
            #[cfg(windows)]
            edited: Some(file),
            entry,
        })
    }

    pub(super) fn of_deleted(
        repo: &Repository,
        path: &Path,
        mode: FileMode,
        selected: &SelectedLines,
    ) -> Result<Self, TrunkError> {
        let kept_in = writing_in_memory(repo)?;
        let text = selected.reverted_in(b"");
        let entry = index_entry(
            path.as_os_str().as_encoded_bytes(),
            kept_in.blob(&text)?,
            mode.into(),
        );

        Ok(Self {
            kept_in,
            #[cfg(windows)]
            edited: None,
            entry,
        })
    }

    #[cfg(windows)]
    pub(super) fn check_out(&self, repo: &Repository) -> Result<(), TrunkError> {
        let edited = self.tree_of(self.edited.as_ref())?;
        let reverted = self.tree_of(Some(&self.entry))?;
        let change = self
            .kept_in
            .diff_tree_to_tree(Some(&edited), Some(&reverted), None)?;

        repo.apply(&change, git2::ApplyLocation::WorkDir, None)
            .map_err(|error| TrunkError::new(Code::LineApplyFailed, error.message()))
    }

    #[cfg(windows)]
    fn tree_of(&self, file: Option<&IndexEntry>) -> Result<git2::Tree<'_>, TrunkError> {
        let mut index = git2::Index::new()?;
        if let Some(entry) = file {
            index.add(entry)?;
        }
        let tree = index.write_tree_to(&self.kept_in)?;

        Ok(self.kept_in.find_tree(tree)?)
    }
}
