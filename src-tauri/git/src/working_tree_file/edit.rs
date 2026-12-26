use super::without_links::{
    ValidatedRelativePath, io_error, no_link_open_options, open_parent, open_regular_file,
    open_regular_file_with,
};
use crate::error::{Code, TrunkError};
use cap_std::fs::{Dir, File, Permissions};
use std::io::{self, Read, Seek, Write};

pub struct WorkingTreeEdit<'a> {
    directory: Dir,
    path: ValidatedRelativePath<'a>,
    permissions: Permissions,
    bytes: Vec<u8>,
}

impl<'a> WorkingTreeEdit<'a> {
    /// # Errors
    ///
    /// Returns `conflict_changed` when a regular file is no longer there, a link in its
    /// place included, and `io_error` when it will not read.
    pub fn open(repo: &git2::Repository, input: &'a str) -> Result<Self, TrunkError> {
        let path = ValidatedRelativePath::parse(input)?;
        let directory = open_parent(repo, &path).map_err(changed_when_gone)?;
        let mut file = open_regular_file(&directory, &path).map_err(changed_when_gone)?;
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
            permissions,
            bytes,
        })
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    #[must_use]
    pub const fn permissions(&self) -> &Permissions {
        &self.permissions
    }

    /// Writes `bytes` over what the file holds. Putting a new file in its place would drop
    /// its access rules and part it from its other hard links and from any program that
    /// has it open.
    ///
    /// # Errors
    ///
    /// Returns `conflict_changed` when the file no longer holds what was read,
    /// `write_error` when it will not take the bytes, and `io_error` when it will not open.
    pub fn overwrite(&self, bytes: &[u8]) -> Result<(), TrunkError> {
        let mut file = self.open_to_write()?;
        let mut current = Vec::new();
        file.read_to_end(&mut current)
            .map_err(|e| io_error(self.path.input, e))?;
        if current != self.bytes {
            return Err(Self::changed());
        }

        write_over(&mut file, bytes).map_err(|refused| {
            let message = match write_over(&mut file, &self.bytes) {
                Ok(()) => refused.to_string(),
                Err(_) => format!(
                    "{} may now be incomplete, because writing it stopped partway: {refused}",
                    self.path.input
                ),
            };

            TrunkError::new(Code::WriteError, message)
        })
    }

    fn open_to_write(&self) -> Result<File, TrunkError> {
        let mut options = no_link_open_options();
        options.write(true);

        open_regular_file_with(&self.directory, &self.path, &options).map_err(changed_when_gone)
    }

    #[must_use]
    pub fn changed() -> TrunkError {
        TrunkError::new(
            Code::ConflictChanged,
            "This conflict changed after the editor opened. Copy your draft and reopen the file to review it before staging.",
        )
    }
}

fn changed_when_gone(error: TrunkError) -> TrunkError {
    if error.code == Code::NotFound {
        WorkingTreeEdit::changed()
    } else {
        error
    }
}

fn write_over(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    file.rewind()?;
    file.write_all(bytes)?;
    file.set_len(bytes.len() as u64)
}

#[cfg(all(test, unix))]
mod tests;
