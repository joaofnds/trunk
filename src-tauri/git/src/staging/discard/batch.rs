use std::collections::HashMap;
use std::io;
use std::path::Path;

use cap_std::fs::Dir;
use git2::{Index, Repository};

use super::destination::Destination;
use super::directories::{descend, working_tree};
use super::recorded_size::forget_outdated;
use super::same_file::stable_during_diff;
#[cfg(unix)]
use super::{
    checkout::{self, ExecutableBit},
    entry::Entry,
};
use crate::error::{Code, TrunkError};
use crate::git_path::{display_git_path, git_path};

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
        self.selected.remove(path).ok_or_else(not_selected)?
    }

    /// A file and a folder that took its place, or the other way round, block each other
    /// until the new one is gone.
    fn take_unblocked(&mut self, path: &Path, mode: u32) -> io::Result<Destination<'a>> {
        let Some((path, found)) = self.selected.remove_entry(path) else {
            return Err(not_selected());
        };

        match found {
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotADirectory | io::ErrorKind::IsADirectory
                ) =>
            {
                Destination::inspect(&self.root, path, Some(mode))
            }
            found => found,
        }
    }

    pub(crate) fn refuse_blocked(&self) -> Result<(), TrunkError> {
        let blocked = self
            .selected
            .iter()
            .filter_map(|(path, found)| Some((path, found.as_ref().err()?)))
            .min_by_key(|(path, _)| **path);

        blocked.map_or(Ok(()), |(path, error)| Err(cannot_restore(path, error)))
    }

    pub(super) fn holds_a_submodule(&self, path: &Path) -> bool {
        self.selected
            .get(path)
            .is_some_and(|found| found.as_ref().is_ok_and(Destination::is_a_submodule))
    }

    pub(crate) fn restore_from_index(
        &mut self,
        paths: &[impl AsRef<Path>],
    ) -> Result<(), TrunkError> {
        let mut index = self.repo.index()?;
        self.restore_from(&mut index, paths)?;

        forget_outdated(self.repo, &self.root, paths)
    }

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
            let Some(entry) = source.get_path(path, 0) else {
                return Err(TrunkError::new(
                    Code::IoError,
                    format!("{} is no longer tracked", path.display()),
                ));
            };

            let destination = self
                .take_unblocked(path, entry.mode)
                .map_err(|error| cannot_restore(path, &error))?;
            if destination.is_a_submodule() {
                return Err(submodules_stay(&[path]));
            }

            destinations.push(destination);
        }

        #[cfg(unix)]
        {
            let executable_bit = ExecutableBit::configured(&self.repo.config()?)?;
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

pub(super) fn submodules_stay(paths: &[impl AsRef<Path>]) -> TrunkError {
    let names: Vec<_> = paths
        .iter()
        .map(|path| display_git_path(path.as_ref().as_os_str().as_encoded_bytes()).text)
        .collect();

    TrunkError::new(
        Code::Unsupported,
        format!(
            "Trunk cannot discard a change to a submodule: {}. Open its folder as a repository and make the change there.",
            names.join(", ")
        ),
    )
}

fn not_selected() -> io::Error {
    io::Error::other("File was not selected for discard")
}

fn cannot_restore(path: &Path, error: &io::Error) -> TrunkError {
    TrunkError::new(
        Code::IoError,
        format!("Cannot restore {}: {error}", path.display()),
    )
}

pub(crate) enum EmptyParent {
    Keep,
    Remove,
}
