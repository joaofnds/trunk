#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub(super) use unix::move_without_replacing;

use std::ffi::OsStr;
use std::path::Path;

use cap_std::fs::{Dir, Metadata};
use git2::{FileMode, Patch, Repository};

use super::changed_or_refused;
use super::directories::open_parent;
use super::same_file::{raw_blob, stable_during_diff};
use crate::error::TrunkError;
use crate::file_mode;
use crate::git_path::GitPath;
use crate::staging::selected_lines::stale_hunk;

pub(in crate::staging) struct Entry<'a> {
    pub(super) parent: Dir,
    pub(super) path: &'a Path,
    pub(super) name: &'a OsStr,
    pub(super) before: Metadata,
    #[cfg(windows)]
    reader: cap_std::fs::File,
}

impl<'a> Entry<'a> {
    pub(in crate::staging) fn before_diff(
        repo: &Repository,
        file_path: &'a GitPath,
    ) -> Result<Self, TrunkError> {
        let unreadable = |error| changed_or_refused(file_path, error);
        let path = file_path.as_path()?;
        let name = path.file_name().ok_or_else(|| stale_hunk(file_path))?;
        let parent = open_parent(repo, path).map_err(unreadable)?;
        #[cfg(windows)]
        let (reader, before) = windows::hold_open(&parent, name)?;
        #[cfg(unix)]
        let before = parent.symlink_metadata(name).map_err(unreadable)?;

        Ok(Self {
            parent,
            path,
            name,
            before,
            #[cfg(windows)]
            reader,
        })
    }

    pub(in crate::staging) fn discard(
        self,
        repo: &Repository,
        patch: Patch<'_>,
    ) -> Result<(), TrunkError> {
        let shown = GitPath::from(self.path);
        let stale = || stale_hunk(&shown);
        let unreadable = |error| changed_or_refused(&shown, error);
        let file = patch.delta().new_file();
        // Git compares cleaned content. Match the directory entry across
        // that read, then check the raw bytes again at removal.
        if file.id().is_zero()
            || file.path_bytes() != Some(shown.as_bytes())
            || (self.before.is_file() && self.before.len() != file.size())
            || mode(&self.before) != file.mode()
        {
            return Err(stale());
        }

        // Release libgit2's mapping before checking for competing opens.
        drop(patch);
        let blob = raw_blob(&self.parent, self.name, &self.before).map_err(unreadable)?;
        let after = self
            .parent
            .symlink_metadata(self.name)
            .map_err(unreadable)?;
        if !stable_during_diff(&self.before, &after) {
            return Err(stale());
        }

        self.remove(repo, blob)
    }
}

fn mode(metadata: &Metadata) -> FileMode {
    if metadata.is_symlink() {
        return FileMode::Link;
    }

    if !metadata.is_file() {
        return FileMode::Unreadable;
    }

    file_mode::of_a_file(&metadata.permissions())
}
