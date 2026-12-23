#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub(super) use unix::move_without_replacing;

use std::ffi::OsStr;
use std::path::Path;

#[cfg(unix)]
use cap_std::fs::PermissionsExt;
use cap_std::fs::{Dir, Metadata};
use git2::{FileMode, Patch, Repository};

use super::directories::open_parent;
use super::same_file::{raw_blob, stable_during_diff};
use crate::error::TrunkError;
use crate::git_path::git_path;
use crate::staging::lines::stale_hunk;

/// A file of the working tree a discard removes, as it was before its diff was read.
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
        raw: &'a [u8],
    ) -> Result<Self, TrunkError> {
        let stale = || stale_hunk(raw);
        let path = git_path(raw)?;
        let name = path.file_name().ok_or_else(stale)?;
        let parent = open_parent(repo, path).map_err(|_| stale())?;
        #[cfg(windows)]
        let (reader, before) = windows::hold_open(&parent, name)?;
        #[cfg(unix)]
        let before = parent.symlink_metadata(name).map_err(|_| stale())?;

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
        let raw = self.path.as_os_str().as_encoded_bytes();
        let stale = || stale_hunk(raw);
        let file = patch.delta().new_file();
        // Git compares cleaned content. Match the directory entry across
        // that read, then check the raw bytes again at removal.
        if file.id().is_zero()
            || file.path_bytes() != Some(raw)
            || (self.before.is_file() && self.before.len() != file.size())
            || mode(&self.before) != file.mode()
        {
            return Err(stale());
        }

        // Release libgit2's mapping before checking for competing opens.
        drop(patch);
        let blob = raw_blob(&self.parent, self.name, &self.before).map_err(|_| stale())?;
        let after = self
            .parent
            .symlink_metadata(self.name)
            .map_err(|_| stale())?;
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

    #[cfg(unix)]
    if metadata.permissions().mode() & 0o100 != 0 {
        return FileMode::BlobExecutable;
    }

    FileMode::Blob
}
