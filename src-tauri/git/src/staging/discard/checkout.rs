use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use cap_fs_ext::DirExt;
use cap_std::fs::{Dir, MetadataExt};
use git2::{Config, Index, Repository, build::CheckoutBuilder};

use super::destination::Destination;
use super::directories::{descend, working_tree};
use super::entry::{Entry, move_without_replacing};
use super::failed;
use super::same_file::{open_regular, stable_during_diff};
use crate::error::{Code, TrunkError};
use crate::repository::writing_in_memory;
use crate::staging::lines::stale_hunk;

/// Which executable bit a file rewritten by a discard ends with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExecutableBit {
    /// The one Git has for it.
    Restored,
    /// The one it had on disk.
    Kept,
}

impl ExecutableBit {
    /// What `core.fileMode` asks for, which Git takes as true where it is unset.
    pub(super) fn configured(config: &Config) -> Self {
        if config.get_bool("core.filemode").unwrap_or(true) {
            Self::Restored
        } else {
            Self::Kept
        }
    }
}

pub(super) fn apply_selection(
    repo: &Repository,
    root: &Dir,
    destination: Destination<'_>,
    expected: git2::Oid,
    change: &git2::Diff<'_>,
) -> Result<(), TrunkError> {
    // Neither the draft nor its edited version belongs in the user's object
    // database. Keep Git's clean filters, but write through a private handle.
    let work = writing_in_memory(repo)?;
    let path = destination.path;
    let mut snapshot = Index::new()?;
    if destination.before.is_some() {
        let mut files = work.index()?;
        files.add_path(path)?;
        let entry = files
            .get_path(path, 0)
            .filter(|file| file.id == expected)
            .ok_or_else(|| stale_hunk(path.as_os_str().as_encoded_bytes()))?;
        snapshot.add(&entry)?;
    }

    let tree = work.find_tree(snapshot.write_tree_to(&work)?)?;
    let mut edited = work
        .apply_to_tree(&tree, change, None)
        .map_err(|error| TrunkError::new(Code::LineApplyFailed, error.message()))?;

    publish(
        &work,
        root,
        &mut edited,
        &[destination],
        ExecutableBit::Kept,
    )
}

pub(super) fn restore(
    repo: &Repository,
    root: &Dir,
    index: &mut Index,
    destinations: Vec<Destination<'_>>,
    executable_bit: ExecutableBit,
) -> Result<(), TrunkError> {
    // Git reads checkout filters from the working tree. Restore the rules
    // from outer directories first so they govern their children.
    let (mut rules, files): (Vec<_>, Vec<_>) = destinations.into_iter().partition(|item| {
        item.path
            .file_name()
            .is_some_and(|name| name == ".gitattributes")
    });
    rules.sort_by_key(|item| item.path.components().count());
    for rule in rules {
        publish(repo, root, index, &[rule], executable_bit)?;
    }

    publish(repo, root, index, &files, executable_bit)
}

// A forced checkout can unlink a new save between inspecting a path and
// writing it. Let Git apply its filters and file modes away from live files.
fn publish(
    repo: &Repository,
    root: &Dir,
    index: &mut Index,
    destinations: &[Destination<'_>],
    executable_bit: ExecutableBit,
) -> Result<(), TrunkError> {
    if destinations.is_empty() {
        return Ok(());
    }

    let (scratch, prepared) = prepare(repo, root, index, destinations).map_err(failed)?;
    let checkout = Checkout {
        repo,
        root,
        prepared: &prepared,
        executable_bit,
    };
    for destination in destinations {
        destination.install(&checkout).map_err(|mut error| {
            error.message = format!(
                "Cannot restore {}: {}",
                destination.path.display(),
                error.message
            );
            error
        })?;
    }

    scratch.close().map_err(failed)
}

fn prepare(
    repo: &Repository,
    root: &Dir,
    index: &mut Index,
    destinations: &[Destination<'_>],
) -> io::Result<(tempfile::TempDir, Dir)> {
    let expected = root.dir_metadata()?;
    let current = working_tree(repo)?.dir_metadata()?;
    if (expected.dev(), expected.ino()) != (current.dev(), current.ino()) {
        return Err(io::Error::other("Working tree changed during discard"));
    }

    let scratch_parent = if std::os::unix::fs::MetadataExt::dev(&std::fs::metadata(repo.path())?)
        == expected.dev()
    {
        repo.path()
    } else {
        repo.workdir()
            .ok_or_else(|| io::Error::other("No working tree"))?
    };
    let scratch = tempfile::Builder::new()
        .prefix(".trunk-checkout-")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir_in(scratch_parent)?;
    let prepared = Dir::open_ambient_dir(scratch.path(), cap_std::ambient_authority())?;
    #[cfg(target_os = "macos")]
    crate::macos_metadata::privatize_new_directory(&prepared.try_clone()?.into_std_file())?;

    let mut checkout = CheckoutBuilder::new();
    checkout
        .force()
        .disable_pathspec_match(true)
        .target_dir(scratch.path())
        .update_index(false);
    for destination in destinations {
        checkout.path(destination.path);
    }

    repo.checkout_index(Some(index), Some(&mut checkout))
        .map_err(io::Error::other)?;

    Ok((scratch, prepared))
}

/// Files prepared away from the working tree at `root`, on their way into it.
struct Checkout<'a> {
    repo: &'a Repository,
    root: &'a Dir,
    prepared: &'a Dir,
    executable_bit: ExecutableBit,
}

impl Destination<'_> {
    fn install(&self, checkout: &Checkout<'_>) -> Result<(), TrunkError> {
        let Checkout {
            repo,
            root,
            prepared,
            executable_bit,
        } = *checkout;
        let stale = || stale_hunk(self.path.as_os_str().as_encoded_bytes());
        let name = self.path.file_name().ok_or_else(stale)?;
        let source = descend(prepared.try_clone().map_err(failed)?, self.path).map_err(failed)?;
        let Some(before) = &self.before else {
            let parent = create_parent(root, self.path).map_err(failed)?;
            return move_without_replacing(&source, name, &parent, name).map_err(|error| {
                if error.kind() == io::ErrorKind::AlreadyExists {
                    stale()
                } else {
                    failed(error)
                }
            });
        };

        let parent = descend(root.try_clone().map_err(failed)?, self.path).map_err(|_| stale())?;
        let current = parent.symlink_metadata(name).map_err(|_| stale())?;
        if !stable_during_diff(before, &current) {
            return Err(stale());
        }

        if before.is_dir() {
            // A checked-out submodule owns its own working tree.
            return Ok(());
        }

        let entry = Entry {
            parent,
            path: self.path,
            name,
            before: before.clone(),
        };
        if before.is_file() {
            entry
                .preserve_access(&source, executable_bit)
                .map_err(failed)?;
        }

        entry.discard_with(repo, self.digest, || {
            move_without_replacing(&source, name, &entry.parent, name)
        })
    }
}

impl Entry<'_> {
    fn preserve_access(&self, source: &Dir, executable_bit: ExecutableBit) -> io::Result<()> {
        use std::os::unix::fs::MetadataExt;
        let prepared = source.symlink_metadata(self.name)?;
        if !prepared.is_file() {
            return Ok(());
        }

        let original = open_regular(&self.parent, self.name, &self.before)?.into_std();
        let replacement = open_regular(source, self.name, &prepared)?.into_std();
        let old_mode = original.metadata()?.mode();
        if old_mode & 0o6000 != 0 {
            return Err(io::Error::other("Cannot replace a setuid or setgid file"));
        }

        let executable = replacement.metadata()?.mode() & 0o100 != 0;
        #[cfg(target_os = "macos")]
        crate::macos_metadata::copy_file_access(crate::macos_metadata::AccessCopy {
            from: &original,
            to: &replacement,
        })?;
        #[cfg(not(target_os = "macos"))]
        replacement.set_permissions(original.metadata()?.permissions())?;

        if executable_bit == ExecutableBit::Restored && executable != (old_mode & 0o100 != 0) {
            let mode = if executable {
                (old_mode & 0o777) | ((old_mode & 0o444) >> 2)
            } else {
                old_mode & 0o666
            };
            replacement.set_permissions(std::fs::Permissions::from_mode(mode))?;
        }

        Ok(())
    }
}

fn create_parent(root: &Dir, path: &Path) -> io::Result<Dir> {
    let mut parent = root.try_clone()?;
    for part in path
        .parent()
        .ok_or_else(|| io::Error::other("Missing parent"))?
    {
        match parent.create_dir(part) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            result => result?,
        }
        parent = parent.open_dir_nofollow(part)?;
    }

    Ok(parent)
}
