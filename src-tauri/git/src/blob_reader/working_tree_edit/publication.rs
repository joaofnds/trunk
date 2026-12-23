//! Putting an edit's bytes in the place of the file it was opened on, in the way
//! each platform can keep another program's write from being lost.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(all(unix, not(target_os = "macos")))]
mod unix;
#[cfg(windows)]
mod windows;

use super::WorkingTreeEdit;
use crate::error::{Code, TrunkError};
use cap_fs_ext::MetadataExt;
use cap_std::fs::File;
#[cfg(not(target_os = "macos"))]
use std::io::{self, Write};
use std::io::{Read, Seek};

impl WorkingTreeEdit<'_> {
    fn matches_displaced(&self, file: &File) -> Result<bool, TrunkError> {
        let expected = self.file.metadata().map_err(write_error)?;
        let metadata = file.metadata().map_err(write_error)?;
        if metadata.dev() != expected.dev()
            || metadata.ino() != expected.ino()
            || metadata.permissions() != self.permissions
        {
            return Ok(false);
        }

        let mut source = file;
        source.rewind().map_err(write_error)?;
        let mut bytes = Vec::new();
        source.read_to_end(&mut bytes).map_err(write_error)?;
        Ok(bytes == self.bytes)
    }
}

fn write_error(error: impl std::fmt::Display) -> TrunkError {
    TrunkError::new(Code::WriteError, error.to_string())
}

#[cfg(not(target_os = "macos"))]
fn overwrite(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    file.rewind()?;
    file.write_all(bytes)?;
    file.set_len(bytes.len() as u64)?;
    file.sync_all()
}

#[cfg(all(test, unix))]
mod tests;
