//! The original is moved into a private directory beside it, edited there where no
//! other program can open it, and moved back under its own name.

use super::super::super::without_links::{
    ValidatedRelativePath, no_link_open_options, open_regular_file,
};
use super::super::WorkingTreeEdit;
use super::{overwrite, write_error};
use crate::error::{Code, TrunkError};
use cap_fs_ext::{DirExt, MetadataExt};
use cap_std::fs::{Dir, DirBuilder, DirBuilderExt, File, Metadata, OpenOptions, OpenOptionsExt};
use rustix::fs::{RenameFlags, renameat_with};
use std::ffi::OsStr;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

/// The displaced original's name in the private directory.
const ORIGINAL: &str = "original";
/// The name there of the bytes the original held before the edit.
const BEFORE: &str = "before";

impl WorkingTreeEdit<'_> {
    pub(in super::super) fn publish(self, bytes: &[u8]) -> Result<(), TrunkError> {
        let parent = self.directory.try_clone().map_err(write_error)?;
        let file = self.path.file_name;
        let (private, recovery) = self.create_private_directory()?;
        if let Err(error) = parent.rename(file, &private, ORIGINAL) {
            let _ = private.remove_open_dir();
            return Err(write_error(error));
        }

        if let Err(error) = self.install_displaced(&private, file, bytes) {
            return restore_after_failure(private, &parent, file, &recovery, error);
        }

        private.remove_open_dir_all().map_err(write_error)
    }

    /// The private directory, and where the original will be in it. One that is
    /// already there holds the original of a save that did not finish.
    fn create_private_directory(&self) -> Result<(Dir, PathBuf), TrunkError> {
        let file = self.path.file_name;
        let key = git2::Oid::hash_object(git2::ObjectType::Blob, file.as_encoded_bytes())?;
        let name = format!(".trunk-merge-{key}");
        let recovery = Path::new(self.path.input)
            .with_file_name(&name)
            .join(ORIGINAL);
        self.directory
            .create_dir_with(&name, DirBuilder::new().mode(0o700))
            .map_err(|error| {
                if error.kind() == io::ErrorKind::AlreadyExists {
                    write_error(format!(
                        "Review the previous save in {} before retrying.",
                        recovery.display()
                    ))
                } else {
                    write_error(error)
                }
            })?;
        let private = self
            .directory
            .open_dir_nofollow(&name)
            .map_err(write_error)?;

        Ok((private, recovery))
    }

    pub(super) fn install_displaced(
        self,
        private: &Dir,
        file: &OsStr,
        bytes: &[u8],
    ) -> Result<(), TrunkError> {
        let original = open_regular_file(private, &ValidatedRelativePath::parse(ORIGINAL)?)?;
        if !self.matches_displaced(&original)? {
            return Err(Self::changed());
        }

        let metadata = original.metadata().map_err(write_error)?;
        drop(original);
        drop(self.file);
        let mut displaced = Displaced::reserve(private, &self.bytes)?;
        let current = displaced.file.metadata().map_err(write_error)?;
        if !is_alone_at(&metadata, &current) || current.permissions() != self.permissions {
            return Err(Self::changed());
        }

        displaced.back_up()?;
        displaced.overwrite(bytes)?;

        displaced.install(bytes, &self.directory, file)
    }
}

/// The displaced original, held open for writing.
struct Displaced<'a> {
    file: File,
    private: &'a Dir,
    before: &'a [u8],
}

impl<'a> Displaced<'a> {
    fn reserve(private: &'a Dir, before: &'a [u8]) -> Result<Self, TrunkError> {
        let file = private
            .open_with(ORIGINAL, no_link_open_options().write(true))
            .map_err(write_error)?;
        #[cfg(target_os = "linux")]
        linux_exclusive(&file).map_err(write_error)?;

        Ok(Self {
            file,
            private,
            before,
        })
    }

    /// Keep the original's bytes beside it, once they are still the ones the edit
    /// was opened on.
    fn back_up(&mut self) -> Result<(), TrunkError> {
        let mut backup = self
            .private
            .open_with(
                BEFORE,
                OpenOptions::new().write(true).create_new(true).mode(0o600),
            )
            .map_err(write_error)?;
        backup
            .write_all(self.before)
            .and_then(|()| backup.sync_all())
            .map_err(write_error)?;

        let mut current = Vec::new();
        self.file.read_to_end(&mut current).map_err(write_error)?;
        if current != self.before {
            return Err(WorkingTreeEdit::changed());
        }

        Ok(())
    }

    fn overwrite(&mut self, bytes: &[u8]) -> Result<(), TrunkError> {
        overwrite(&mut self.file, bytes).map_err(|error| self.roll_back(&error))
    }

    /// Give the file its name back. Where another file has taken the name, the bytes
    /// written here are taken back too, unless another program changed them.
    fn install(mut self, bytes: &[u8], directory: &Dir, file: &OsStr) -> Result<(), TrunkError> {
        let Err(error) = install_new(self.private, OsStr::new(ORIGINAL), directory, file) else {
            return Ok(());
        };

        let mut written = Vec::new();
        self.file
            .rewind()
            .and_then(|()| self.file.read_to_end(&mut written))
            .map_err(|error| TrunkError::new(Code::MergeRecovery, error.to_string()))?;
        if written != bytes {
            return Err(WorkingTreeEdit::changed());
        }

        Err(self.roll_back(&error))
    }

    /// Put the original bytes back after `error`, and answer what went wrong.
    fn roll_back(&mut self, error: &io::Error) -> TrunkError {
        match overwrite(&mut self.file, self.before) {
            Ok(()) => write_error(error),
            Err(restore) => TrunkError::new(
                Code::MergeRecovery,
                format!(
                    "Save failed ({error}) and the original could not be restored ({restore})."
                ),
            ),
        }
    }
}

/// Whether `now` is the file `before` was, with no second name for it.
fn is_alone_at(before: &Metadata, now: &Metadata) -> bool {
    before.dev() == now.dev() && before.ino() == now.ino() && now.nlink() == 1
}

/// Put the displaced file back under its name, and answer with `error` and where
/// anything that could not go back is kept.
pub(super) fn restore_after_failure(
    private: Dir,
    parent: &Dir,
    file: &OsStr,
    recovery: &Path,
    error: TrunkError,
) -> Result<(), TrunkError> {
    let restore = install_new(&private, OsStr::new(ORIGINAL), parent, file);
    if error.code == Code::MergeRecovery {
        let before = recovery.with_file_name(BEFORE);
        return Err(TrunkError::new(
            Code::MergeRecovery,
            format!(
                "{} The original bytes are preserved at {}.",
                error.message,
                before.display()
            ),
        ));
    }
    if restore.is_err() {
        return Err(TrunkError::new(
            Code::ConflictChanged,
            format!(
                "{}. The displaced file is preserved at {}.",
                error.message,
                recovery.display()
            ),
        ));
    }

    private.remove_open_dir_all().map_err(write_error)?;
    Err(error)
}

fn install_new(from: &Dir, source: &OsStr, into: &Dir, target: &OsStr) -> io::Result<()> {
    match renameat_with(from, source, into, target, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(()),
        Err(rustix::io::Errno::NOTSUP | rustix::io::Errno::NOSYS | rustix::io::Errno::INVAL) => {
            from.hard_link(source, into, target)?;
            from.remove_file(source)
        }
        Err(e) => Err(e.into()),
    }
}

#[cfg(target_os = "linux")]
fn linux_exclusive(file: &File) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    // The only directory entry now resides in the private recovery directory.
    // A conflicting open descriptor prevents taking the write lease.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETLEASE, libc::F_WRLCK) } == -1 {
        return Err(io::Error::other(format!(
            "Could not reserve the original file for writing. Close other editors or save and stage it manually. {}",
            io::Error::last_os_error()
        )));
    }
    // We join no notification loop. A lease break must not signal the GUI.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETOWN, 0) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
