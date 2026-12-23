mod publication;

use super::without_links::{ValidatedRelativePath, io_error, open_parent, open_regular_file};
use crate::error::{Code, TrunkError};
use cap_std::fs::Dir;
use std::io::{self, Read};

/// An open destination and the bytes a resolution must still agree with.
pub struct WorkingTreeEdit<'a> {
    directory: Dir,
    path: ValidatedRelativePath<'a>,
    file: cap_std::fs::File,
    permissions: cap_std::fs::Permissions,
    bytes: Vec<u8>,
}

impl<'a> WorkingTreeEdit<'a> {
    /// # Errors
    ///
    /// Refuses missing files, links and non-regular paths below the workdir.
    pub fn open(repo: &git2::Repository, input: &'a str) -> Result<Self, TrunkError> {
        let path = ValidatedRelativePath::parse(input)?;
        let directory = open_parent(repo, &path)?;
        let mut file = open_regular_file(&directory, &path)?;
        let permissions = file
            .metadata()
            .map_err(|e| io_error(input, e))?
            .permissions();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|e| io_error(input, e))?;

        Ok(Self {
            directory,
            path,
            file,
            permissions,
            bytes,
        })
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    #[cfg(unix)]
    #[must_use]
    pub fn executable(&self) -> bool {
        use cap_std::fs::PermissionsExt;

        self.permissions.mode() & 0o100 != 0
    }

    #[cfg(not(unix))]
    #[must_use]
    pub const fn executable(&self) -> bool {
        false
    }

    /// # Errors
    ///
    /// Returns `conflict_changed` if the path or content changed while staging,
    /// or a filesystem error if the replacement could not be prepared or installed.
    pub fn replace(self, repo: &git2::Repository, bytes: &[u8]) -> Result<(), TrunkError> {
        let current = Self::open(repo, self.path.input).map_err(|_| Self::changed())?;
        if !self.same_file(&current)? || self.bytes != current.bytes {
            return Err(Self::changed());
        }
        if self.bytes == bytes {
            return Ok(());
        }

        drop(current);
        #[cfg(target_os = "macos")]
        {
            self.publish_recoverable(repo, bytes)
        }
        #[cfg(not(target_os = "macos"))]
        self.publish(bytes)
    }

    fn same_file(&self, other: &Self) -> Result<bool, TrunkError> {
        use cap_fs_ext::MetadataExt;
        let metadata =
            |f: io::Result<cap_std::fs::Metadata>| f.map_err(|e| io_error(self.path.input, e));
        let same = |a: cap_std::fs::Metadata, b: cap_std::fs::Metadata| {
            a.dev() == b.dev() && a.ino() == b.ino()
        };
        Ok(same(
            metadata(self.file.metadata())?,
            metadata(other.file.metadata())?,
        ) && same(
            metadata(self.directory.dir_metadata())?,
            metadata(other.directory.dir_metadata())?,
        ) && self.permissions == other.permissions)
    }

    #[must_use]
    pub fn changed() -> TrunkError {
        TrunkError::new(
            Code::ConflictChanged,
            "This conflict changed after the editor opened. Copy your draft and reopen the file to review it before staging.",
        )
    }
}
