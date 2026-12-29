use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;

use cap_fs_ext::DirExt;
use cap_std::fs::{Dir, DirBuilder, DirBuilderExt, MetadataExt};
use git2::{ObjectType, Oid, Repository};
use rustix::fs::{RenameFlags, renameat_with};

use super::Entry;
use crate::error::{Code, TrunkError};
use crate::git_path::GitPath;
use crate::staging::discard::directories::open_parent;
use crate::staging::discard::same_file::{hash_file, open_regular, raw_blob, same_file};
use crate::staging::discard::{changed_or_refused, failed};
#[cfg(target_os = "macos")]
use crate::staging::discard::{macos, same_file::stable_during_diff};
use crate::staging::selected_lines::stale_hunk;

impl Entry<'_> {
    pub(super) fn remove(self, repo: &Repository, blob: [u8; 32]) -> Result<(), TrunkError> {
        self.discard_with(repo, Some(blob), || Ok(()))
    }

    pub(in crate::staging::discard) fn discard_with(
        &self,
        repo: &Repository,
        blob: Option<[u8; 32]>,
        install: impl FnOnce() -> io::Result<()>,
    ) -> Result<(), TrunkError> {
        let (private, saved) = self.displace().map_err(failed)?;
        let original = OsStr::new("original");
        let result = self
            .verify_isolated(repo, &private, original, blob)
            .and_then(|()| install().map_err(failed))
            .and_then(|()| remove_original(&private, original).map_err(failed));
        if let Err(error) = &result
            && move_without_replacing(&private, original, &self.parent, self.name).is_err()
        {
            return Err(TrunkError::new(
                Code::LineApplyFailed,
                format!(
                    "{} The displaced file is preserved at {}.",
                    error.message,
                    saved.display()
                ),
            ));
        }

        private.remove_open_dir().map_err(failed)?;

        result
    }

    fn displace(&self) -> io::Result<(Dir, PathBuf)> {
        let key = Oid::hash_object(ObjectType::Blob, self.name.as_encoded_bytes())
            .map_err(io::Error::other)?;
        let directory = format!(".trunk-discard-{key}");
        let original = OsStr::new("original");
        let saved = self.path.with_file_name(&directory).join(original);
        let mut builder = DirBuilder::new();
        builder.mode(0o700);

        self.parent
            .create_dir_with(&directory, &builder)
            .map_err(|error| {
                if error.kind() == io::ErrorKind::AlreadyExists {
                    return io::Error::new(
                        error.kind(),
                        format!(
                            "Check {} for a previous discard before retrying.",
                            saved.display()
                        ),
                    );
                }

                error
            })?;
        let private = self.parent.open_dir_nofollow(&directory)?;
        if let Err(error) = self.isolate(&private, original) {
            private.remove_open_dir()?;
            return Err(error);
        }

        Ok((private, saved))
    }

    fn isolate(&self, private: &Dir, original: &OsStr) -> io::Result<()> {
        #[cfg(target_os = "macos")]
        crate::macos_metadata::privatize_new_directory(&private.try_clone()?.into_std_file())?;

        move_without_replacing(&self.parent, self.name, private, original)
    }

    fn verify_isolated(
        &self,
        repo: &Repository,
        private: &Dir,
        original: &OsStr,
        blob: Option<[u8; 32]>,
    ) -> Result<(), TrunkError> {
        let parent = self.parent.dir_metadata().map_err(failed)?;
        let current = open_parent(repo, self.path).and_then(|dir| dir.dir_metadata());
        let shown = GitPath::from(self.path);
        let stale = || stale_hunk(&shown);
        if !current.is_ok_and(|dir| dir.dev() == parent.dev() && dir.ino() == parent.ino()) {
            return Err(stale());
        }

        if self.before.is_file() {
            let file = open_regular(private, original, &self.before)
                .map_err(|error| changed_or_refused(&shown, error))?;
            // A writer can follow the rename through its open descriptor. Check
            // before the last read so a save followed by close cannot slip past it.
            #[cfg(target_os = "macos")]
            {
                let opened = file.metadata().map_err(failed)?;
                macos::require_only_open(&file).map_err(failed)?;
                if !same_file(&self.before, &opened)
                    || !stable_during_diff(&opened, &file.metadata().map_err(failed)?)
                {
                    return Err(stale());
                }
            }
            if let Some(expected) = blob
                && hash_file(file, self.before.len()).ok() != Some(expected)
            {
                return Err(stale());
            }
        } else if !private
            .symlink_metadata(original)
            .is_ok_and(|now| same_file(&self.before, &now))
            || blob.is_some_and(|expected| {
                raw_blob(private, original, &self.before).ok() != Some(expected)
            })
        {
            return Err(stale());
        }

        Ok(())
    }
}

fn remove_original(private: &Dir, original: &OsStr) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    match macos::unlink_if_idle(private, original) {
        Err(error) if error.raw_os_error() == Some(libc::EINVAL) => {}
        result => return result,
    }

    private.remove_file(original)
}

pub(in crate::staging::discard) fn move_without_replacing(
    from: &Dir,
    original: &OsStr,
    into: &Dir,
    name: &OsStr,
) -> io::Result<()> {
    renameat_with(from, original, into, name, RenameFlags::NOREPLACE).map_err(Into::into)
}
