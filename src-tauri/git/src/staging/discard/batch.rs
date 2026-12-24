use std::collections::HashMap;
use std::io;
use std::path::Path;

use cap_std::fs::Dir;
use git2::{Index, Repository};

use super::destination::Destination;
use super::directories::{descend, working_tree};
use super::same_file::stable_during_diff;
#[cfg(unix)]
use super::{
    checkout::{self, ExecutableBit},
    entry::Entry,
};
use crate::error::{Code, TrunkError};
use crate::git_path::git_path;

/// A snapshot of the selected paths before Git classifies them.
///
/// An editor can recreate a deleted path during status or replace an
/// untracked file while tracked files are being restored.
pub(crate) struct DiscardBatch<'a> {
    repo: &'a Repository,
    root: Dir,
    selected: HashMap<&'a Path, io::Result<Destination<'a>>>,
}

impl<'a> DiscardBatch<'a> {
    /// # Errors
    ///
    /// Rejects invalid paths, a bare repository or an unreadable index.
    /// Keep per-file errors for the operation that consumes the path so
    /// one busy untracked file cannot prevent the others being removed.
    pub(crate) fn inspect(
        repo: &'a Repository,
        paths: impl IntoIterator<Item = &'a Path>,
    ) -> Result<Self, TrunkError> {
        if repo.workdir().is_none() {
            return Err(TrunkError::new(
                Code::BareRepo,
                "Cannot discard in a bare repository",
            ));
        }

        let root = working_tree(repo)?;
        let index = repo.index()?;
        let mut selected = HashMap::new();
        for path in paths {
            let path = git_path(path.as_os_str().as_encoded_bytes())?;
            let mode = index.get_path(path, 0).map(|entry| entry.mode);
            selected.insert(path, Destination::inspect(&root, path, mode));
        }

        Ok(Self {
            repo,
            root,
            selected,
        })
    }

    fn take(&mut self, path: &Path) -> io::Result<Destination<'a>> {
        self.selected
            .remove(path)
            .ok_or_else(|| io::Error::other("File was not selected for discard"))?
    }

    /// Refuses the selection when any of its paths cannot be replaced, naming the first by
    /// name.
    ///
    /// # Errors
    ///
    /// Returns `io_error` for a path that is obstructed or that another program holds open.
    pub(crate) fn refuse_blocked(&self) -> Result<(), TrunkError> {
        let blocked = self
            .selected
            .iter()
            .filter_map(|(path, found)| Some((path, found.as_ref().err()?)))
            .min_by_key(|(path, _)| **path);

        blocked.map_or(Ok(()), |(path, error)| Err(cannot_restore(path, error)))
    }

    /// Restore the tracked selection, leaving the index untouched.
    ///
    /// # Errors
    ///
    /// Refuses a changed or obstructed path, or a failed checkout.
    pub(crate) fn restore_from_index(
        &mut self,
        paths: &[impl AsRef<Path>],
    ) -> Result<(), TrunkError> {
        let mut index = self.repo.index()?;

        self.restore_from(&mut index, paths)
    }

    /// Restore `paths` to what `source` holds for them, leaving the repository's index
    /// untouched.
    ///
    /// # Errors
    ///
    /// Refuses a changed or obstructed path, or a failed checkout.
    pub(crate) fn restore_from(
        &mut self,
        source: &mut Index,
        paths: &[impl AsRef<Path>],
    ) -> Result<(), TrunkError> {
        // A checkout without pathspecs would restore the entire working tree.
        if paths.is_empty() {
            return Ok(());
        }

        let mut destinations = Vec::with_capacity(paths.len());
        for path in paths {
            let path = path.as_ref();
            if source.get_path(path, 0).is_none() {
                return Err(TrunkError::new(
                    Code::IoError,
                    format!("{} is no longer tracked", path.display()),
                ));
            }
            destinations.push(
                self.take(path)
                    .map_err(|error| cannot_restore(path, &error))?,
            );
        }

        #[cfg(unix)]
        {
            let executable_bit = ExecutableBit::configured(&self.repo.config()?);
            checkout::restore(self.repo, &self.root, source, destinations, executable_bit)
                .map_err(|error| TrunkError::new(Code::IoError, error.message))
        }
        #[cfg(windows)]
        {
            let mut checkout = git2::build::CheckoutBuilder::new();
            checkout
                .force()
                .disable_pathspec_match(true)
                .update_index(false);
            for destination in destinations {
                destination.check_current(&self.root)?;
                checkout.path(destination.path);
            }
            self.repo
                .checkout_index(Some(source), Some(&mut checkout))?;
            Ok(())
        }
    }

    /// Remove one untracked file only if it still matches the selection.
    ///
    /// # Errors
    ///
    /// Returns the filesystem error on an unsafe or failed removal.
    pub(crate) fn remove_untracked(&mut self, path: &Path, empty: EmptyParent) -> io::Result<()> {
        let destination = self.take(path)?;
        let name = path
            .file_name()
            .ok_or_else(|| io::Error::other("Missing file name"))?;
        let parent = descend(self.root.try_clone()?, path)?;
        let now = parent.symlink_metadata(name)?;
        let changed = || io::Error::other("File changed during discard");
        let before = destination.before.ok_or_else(changed)?;
        if !stable_during_diff(&before, &now) {
            return Err(changed());
        }

        #[cfg(unix)]
        Entry {
            parent: parent.try_clone()?,
            path,
            name,
            before,
        }
        .discard_with(self.repo, destination.digest, || Ok(()))
        .map_err(|error| io::Error::other(error.message))?;
        #[cfg(windows)]
        parent.remove_file(name)?;

        drop(parent);
        if matches!(empty, EmptyParent::Remove) {
            self.remove_emptied_folders(path);
        }

        Ok(())
    }

    /// Stops at the first folder that still holds something, which will not go.
    fn remove_emptied_folders(&self, path: &Path) {
        for folder in path.ancestors().skip(1) {
            let Some(name) = folder.file_name() else {
                return;
            };
            let removed = self
                .root
                .try_clone()
                .and_then(|root| descend(root, folder))
                .and_then(|parent| parent.remove_dir(name));
            if removed.is_err() {
                return;
            }
        }
    }
}

fn cannot_restore(path: &Path, error: &io::Error) -> TrunkError {
    TrunkError::new(
        Code::IoError,
        format!("Cannot restore {}: {error}", path.display()),
    )
}

/// What to do with the folders a removal leaves empty.
pub(crate) enum EmptyParent {
    Keep,
    Remove,
}
