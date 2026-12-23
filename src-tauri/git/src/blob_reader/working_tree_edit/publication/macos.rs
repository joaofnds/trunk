//! Advisory locks cannot exclude a writer that already has the original open.
//! Retain the displaced inode in this worktree's Git directory and publish the
//! approved bytes on a separate inode. A late writer then updates the original.

mod recovery;

use super::super::super::without_links::{no_link_open_options, open_parent};
use super::super::WorkingTreeEdit;
use super::write_error;
use crate::error::{Code, TrunkError};
use crate::macos_metadata::{FileAccess, FileAttributes, withhold_access};
use cap_std::fs::{Dir, MetadataExt};
use recovery::{ORIGINAL, Recovery, new_file};
use rustix::fs::{RenameFlags, renameat_with};
use std::ffi::OsStr;
use std::io::{self, Write};
use std::os::fd::AsRawFd;

/// The name in the recovery entry of an edit that was taken back.
const WITHDRAWN: &str = "withdrawn";

impl WorkingTreeEdit<'_> {
    pub(in super::super) fn publish_recoverable(
        self,
        repo: &git2::Repository,
        bytes: &[u8],
    ) -> Result<(), TrunkError> {
        self.publish_with_exchange(repo, bytes, exchange_original)
    }

    fn publish_with_exchange(
        self,
        repo: &git2::Repository,
        bytes: &[u8],
        exchange: impl FnOnce(&Dir, &Dir, &OsStr) -> io::Result<()>,
    ) -> Result<(), TrunkError> {
        let source = self.lock_source()?;
        let recovery = Recovery::create(repo, &self.directory)?;
        match self.exchange_with_resolution(repo, &recovery, &source, bytes, exchange) {
            Ok(resolution) => self.finish_exchange(repo, recovery, &source, &resolution),
            Err(error) => {
                // No exchange took place. Both the working file and index are intact.
                recovery.discard();
                Err(error)
            }
        }
    }

    /// The working file, held open and locked, while it is still the one the edit was
    /// opened on.
    fn lock_source(&self) -> Result<std::fs::File, TrunkError> {
        // A replacement must require the same write access as editing the original.
        let source = self
            .directory
            .open_with(self.path.file_name, no_link_open_options().write(true))
            .map_err(write_error)?;
        if !self.matches_displaced(&source)? || source.metadata().map_err(write_error)?.nlink() != 1
        {
            return Err(Self::changed());
        }

        let source = source.into_std();
        source.try_lock().map_err(write_error)?;

        Ok(source)
    }

    fn exchange_with_resolution(
        &self,
        repo: &git2::Repository,
        recovery: &Recovery,
        source: &std::fs::File,
        bytes: &[u8],
        exchange: impl FnOnce(&Dir, &Dir, &OsStr) -> io::Result<()>,
    ) -> Result<PreparedResolution, TrunkError> {
        recovery.record_path(self.path.input).map_err(write_error)?;
        let resolution = prepare_resolution(&recovery.entry, source, bytes).map_err(write_error)?;
        // Reopen the user's path after preparation. Ancestor directories can
        // move while the output and its metadata are being written.
        let current = Self::open(repo, self.path.input)?;
        if !self.same_file(&current)? || current.bytes != self.bytes {
            return Err(Self::changed());
        }

        // The recovery name starts with the resolution. The kernel exchanges
        // both names together, so even a process exit cannot leave a hole.
        exchange(&recovery.entry, &self.directory, self.path.file_name).map_err(|error| {
            write_error(format!(
                "Could not exchange {} with {}: {error}",
                self.path.input,
                recovery.original.display()
            ))
        })?;

        Ok(resolution)
    }

    fn finish_exchange(
        &self,
        repo: &git2::Repository,
        recovery: Recovery,
        source: &std::fs::File,
        prepared: &PreparedResolution,
    ) -> Result<(), TrunkError> {
        self.verify_exchange(repo, &recovery, &prepared.file)
            .and_then(|()| prepared.take_access_of(source))
            .and_then(|()| self.verify_exchange(repo, &recovery, &prepared.file))
            .or_else(|error| self.undo_exchange(recovery, &prepared.file, error, exchange_original))
    }

    /// Refuses unless the resolution is at the working path, in the directory the edit
    /// was opened in, and the original is in the recovery entry with no other name.
    fn verify_exchange(
        &self,
        repo: &git2::Repository,
        recovery: &Recovery,
        resolution: &std::fs::File,
    ) -> Result<(), TrunkError> {
        let parent = open_parent(repo, &self.path)?;
        let directory = parent.dir_metadata().map_err(write_error)?;
        let opened_in = self.directory.dir_metadata().map_err(write_error)?;
        let installed = parent
            .symlink_metadata(self.path.file_name)
            .map_err(write_error)?;
        let displaced = recovery
            .entry
            .symlink_metadata(ORIGINAL)
            .map_err(write_error)?;
        let original = self.file.metadata().map_err(write_error)?;

        let is_exchanged = Inode::of(&directory) == Inode::of(&opened_in)
            && Inode::of(&installed) == Inode::of_open(resolution).map_err(write_error)?
            && Inode::of(&displaced) == Inode::of(&original)
            && displaced.nlink() == 1;
        if !is_exchanged {
            return Err(Self::changed());
        }

        Ok(())
    }

    /// Exchange back without ever vacating the working pathname. If an intervening
    /// rename wins the race with rollback, put its file back when the path is still
    /// ours to restore. Both entries stay reachable even if the process exits.
    fn undo_exchange(
        &self,
        recovery: Recovery,
        resolution: &std::fs::File,
        reason: TrunkError,
        mut exchange: impl FnMut(&Dir, &Dir, &OsStr) -> io::Result<()>,
    ) -> Result<(), TrunkError> {
        let name = self.path.file_name;
        let Recovery { entry, original } = &recovery;
        let retained = |error: io::Error| {
            TrunkError::new(
                Code::ConflictChanged,
                format!(
                    "{} The working file changed during recovery ({error}). Compare the working file with {}.",
                    reason.message,
                    original.display()
                ),
            )
        };
        let at_working_path = || {
            self.directory
                .symlink_metadata(name)
                .map(|found| Inode::of(&found))
        };
        let at_recovery_path = || {
            entry
                .symlink_metadata(ORIGINAL)
                .map(|found| Inode::of(&found))
        };

        let withdrawn = Inode::of_open(resolution).map_err(retained)?;
        let mut expected = withdrawn;
        // A second exchange is needed only if a different file arrived inside
        // the first exchange. Stop if the names continue to change.
        for _ in 0..2 {
            if at_working_path().map_err(retained)? != expected {
                return Err(retained(io::Error::other("a later replacement was kept")));
            }

            let restoring = at_recovery_path().map_err(retained)?;
            exchange(entry, &self.directory, name).map_err(retained)?;
            if at_recovery_path().map_err(retained)? != expected {
                expected = restoring;
                continue;
            }

            if expected != withdrawn {
                return Err(retained(io::Error::other(
                    "a later replacement was restored",
                )));
            }

            entry.rename(ORIGINAL, entry, WITHDRAWN).map_err(retained)?;
            return Err(restored(reason, &recovery, resolution));
        }

        Err(retained(io::Error::other(
            "another program is still replacing this path",
        )))
    }
}

/// The failure of an edit whose original is back in its place.
fn restored(reason: TrunkError, recovery: &Recovery, withdrawn: &std::fs::File) -> TrunkError {
    use std::os::unix::fs::PermissionsExt;
    // An editor may already have opened the withdrawn resolution, and validation may
    // have failed before the working permissions were installed. The withdrawn file
    // is private again.
    if let Err(error) = withdrawn.set_permissions(std::fs::Permissions::from_mode(0o600)) {
        return write_error(error);
    }

    TrunkError::new(
        reason.code,
        format!(
            "{} The previous working file was restored. The withdrawn output is at {}.",
            reason.message,
            recovery.original.with_file_name(WITHDRAWN).display()
        ),
    )
}

fn exchange_original(entry: &Dir, directory: &Dir, name: &OsStr) -> io::Result<()> {
    renameat_with(entry, ORIGINAL, directory, name, RenameFlags::EXCHANGE).map_err(Into::into)
}

/// Which file a name leads to.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Inode {
    device: u64,
    number: u64,
}

impl Inode {
    fn of(metadata: &cap_std::fs::Metadata) -> Self {
        Self {
            device: metadata.dev(),
            number: metadata.ino(),
        }
    }

    fn of_open(file: &std::fs::File) -> io::Result<Self> {
        use std::os::unix::fs::MetadataExt as _;
        let metadata = file.metadata()?;

        Ok(Self {
            device: metadata.dev(),
            number: metadata.ino(),
        })
    }
}

struct PreparedResolution {
    file: std::fs::File,
    access: FileAccess,
    attributes: FileAttributes,
}

impl PreparedResolution {
    /// Give the resolution the access rules `source` has, unless they or its other
    /// metadata changed since they were read.
    fn take_access_of(&self, source: &std::fs::File) -> Result<(), TrunkError> {
        let is_unchanged = FileAttributes::capture(source).map_err(write_error)? == self.attributes
            && self.access.matches(source).map_err(write_error)?;
        if !is_unchanged {
            return Err(WorkingTreeEdit::changed());
        }

        // This is the access-policy handoff. The verified ACL and mode
        // take effect together, on the resolution inode we still hold.
        self.access.apply(&self.file).map_err(write_error)?;
        let is_handed_over = self.access.matches(&self.file).map_err(write_error)?
            && self.access.matches(source).map_err(write_error)?;
        if !is_handed_over {
            return Err(WorkingTreeEdit::changed());
        }

        Ok(())
    }
}

fn prepare_resolution(
    entry: &Dir,
    source: &std::fs::File,
    bytes: &[u8],
) -> io::Result<PreparedResolution> {
    let access = FileAccess::capture(source)?;
    let mut output = new_file(entry, ORIGINAL)?.into_std();
    // Darwin's copyfile omits inherited ACL entries. Copy stat data and xattrs
    // here. Its saved access rules are installed only after the exchange.
    if unsafe {
        libc::fcopyfile(
            source.as_raw_fd(),
            output.as_raw_fd(),
            std::ptr::null_mut(),
            libc::COPYFILE_STAT | libc::COPYFILE_XATTR,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    output.write_all(bytes)?;
    let attributes = FileAttributes::capture(&output)?;
    if FileAttributes::capture(source)? != attributes || !access.matches(source)? {
        return Err(io::Error::other(
            "Could not preserve the working file's metadata.",
        ));
    }
    withhold_access(&output)?;
    output.sync_all()?;
    Ok(PreparedResolution {
        file: output,
        access,
        attributes,
    })
}

#[cfg(test)]
mod tests;
