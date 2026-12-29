use std::collections::HashSet;
use std::path::Path;

use git2::{DiffFile, Index, IndexEntry, Oid, Repository};

use crate::error::TrunkError;
use crate::git_path::GitPath;
use crate::git_path::git_path;
use crate::index_change::change_index_in_turn;
use crate::index_entry::index_entry;
use crate::staging::paths::{add_beside, ensure_no_conflicts};
use crate::staging::selected_lines::stale_hunk;

pub(super) struct IndexEdit<'p> {
    pub(super) file_path: &'p GitPath,
    pub(super) staged: DiffFile<'p>,
    pub(super) towards: DiffFile<'p>,
    pub(super) text: Vec<u8>,
}

impl IndexEdit<'_> {
    pub(super) fn write(&self, repo: &Repository) -> Result<(), TrunkError> {
        let path = git_path(self.path_of(&self.staged))?;
        let entry = self.entry(repo)?;

        change_index_in_turn(repo, |index| {
            ensure_no_conflicts(index, &HashSet::from([path]))?;
            if held_in(index, path) != held_by(&self.staged) {
                return Err(stale_hunk(self.file_path));
            }

            index.remove_path(path)?;

            entry
                .as_ref()
                .map_or(Ok(()), |entry| add_beside(index, entry))
        })
    }

    /// `None` when the other side has no file and no line is left. A file both sides hold
    /// keeps its staged mode, since only its lines were chosen.
    fn entry(&self, repo: &Repository) -> Result<Option<IndexEntry>, TrunkError> {
        if !self.towards.exists() && self.text.is_empty() {
            return Ok(None);
        }

        let mode = if self.staged.exists() {
            self.staged.mode()
        } else {
            self.towards.mode()
        };
        let id = repo.blob(&self.text)?;

        Ok(Some(index_entry(
            self.path_of(&self.towards),
            id,
            mode.into(),
        )))
    }

    fn path_of<'a>(&'a self, side: &DiffFile<'a>) -> &'a [u8] {
        side.path_bytes()
            .unwrap_or_else(|| self.file_path.as_bytes())
    }
}

fn held_in(index: &Index, path: &Path) -> Option<(Oid, u32)> {
    index.get_path(path, 0).map(|entry| (entry.id, entry.mode))
}

fn held_by(side: &DiffFile<'_>) -> Option<(Oid, u32)> {
    side.exists().then(|| (side.id(), side.mode().into()))
}
