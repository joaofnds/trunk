use super::recovery::{ORIGINAL, new_file};
use super::{WorkingTreeEdit, write_error};
use crate::error::TrunkError;
use crate::macos_metadata::{FileAccess, FileAttributes, withhold_access};
use cap_std::fs::Dir;
use std::io::{self, Write};
use std::os::fd::AsRawFd;

/// The edit's bytes in the recovery entry, with the working file's metadata and none of its
/// access rules.
pub(super) struct PreparedResolution {
    pub(super) file: std::fs::File,
    access: FileAccess,
    attributes: FileAttributes,
}

impl PreparedResolution {
    pub(super) fn write(entry: &Dir, source: &std::fs::File, bytes: &[u8]) -> io::Result<Self> {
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

        Ok(Self {
            file: output,
            access,
            attributes,
        })
    }

    /// Give the resolution the access rules `source` has, unless they or its other
    /// metadata changed since they were read.
    pub(super) fn take_access_of(&self, source: &std::fs::File) -> Result<(), TrunkError> {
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
