use std::io;
use std::path::Path;

#[cfg(windows)]
use cap_fs_ext::MetadataExt;
#[cfg(unix)]
use cap_std::fs::MetadataExt;
use cap_std::fs::{Dir, Metadata};

use super::directories::descend;
#[cfg(unix)]
use super::same_file::raw_blob;
#[cfg(windows)]
use super::same_file::same_file;
#[cfg(target_os = "macos")]
use super::{macos, same_file::open_regular};
use crate::file_mode;

/// A path a discard writes to, with what it held when the discard was asked for.
///
/// Even with exact pathspecs a forced checkout can remove a whole directory, unlink a
/// file blocking a parent, or write through a link to another file.
pub(super) struct Destination<'a> {
    pub(super) path: &'a Path,
    pub(super) before: Option<Metadata>,
    #[cfg(unix)]
    pub(super) digest: Option<[u8; 32]>,
}

impl<'a> Destination<'a> {
    /// A submodule's folder holds a repository with work of its own. No other folder is a
    /// place a discard writes to.
    pub(super) fn is_a_submodule(&self) -> bool {
        self.before.as_ref().is_some_and(Metadata::is_dir)
    }

    #[cfg(windows)]
    pub(super) fn check_current(&self, root: &Dir) -> io::Result<()> {
        let current = Self::inspect(root, self.path, None)?;
        match (&self.before, &current.before) {
            (None, None) => Ok(()),
            (Some(before), Some(now)) if same_file(before, now) => Ok(()),
            _ => Err(io::Error::other("File changed during discard")),
        }
    }

    pub(super) fn inspect(
        root: &Dir,
        path: &'a Path,
        target_mode: Option<u32>,
    ) -> io::Result<Self> {
        let name = path
            .file_name()
            .ok_or_else(|| io::Error::other("Missing file name"))?;
        let entry = descend(root.try_clone()?, path).and_then(|parent| {
            let metadata = parent.symlink_metadata(name)?;
            Ok((parent, metadata))
        });
        let (parent, metadata) = match entry {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Self {
                    path,
                    before: None,
                    #[cfg(unix)]
                    digest: None,
                });
            }
            result => result?,
        };

        let submodule = metadata.is_dir() && target_mode.is_some_and(file_mode::is_submodule);
        let link = metadata.is_symlink() && target_mode.is_none_or(file_mode::is_link);
        if !submodule && !link && (!metadata.is_file() || metadata.nlink() > 1) {
            let kind = if metadata.is_dir() {
                io::ErrorKind::IsADirectory
            } else {
                io::ErrorKind::Other
            };
            return Err(io::Error::new(
                kind,
                "Move the directory or link aside, then try again.",
            ));
        }

        #[cfg(target_os = "macos")]
        if metadata.is_file() {
            macos::require_only_open(&open_regular(&parent, name, &metadata)?)?;
        }

        #[cfg(unix)]
        let digest = if submodule {
            None
        } else {
            Some(raw_blob(&parent, name, &metadata)?)
        };
        drop(parent);

        Ok(Self {
            path,
            before: Some(metadata),
            #[cfg(unix)]
            digest,
        })
    }
}
