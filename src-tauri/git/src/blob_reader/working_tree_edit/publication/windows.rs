use super::super::super::without_links::no_link_open_options;
use super::super::WorkingTreeEdit;
use super::{overwrite, write_error};
use crate::error::TrunkError;
use cap_fs_ext::MetadataExt;
use cap_std::fs::OpenOptionsExt;

impl WorkingTreeEdit<'_> {
    pub(in super::super) fn publish(self, bytes: &[u8]) -> Result<(), TrunkError> {
        let mut options = no_link_open_options();
        // FILE_SHARE_READ denies competing writers and renames until this handle closes.
        options.write(true).share_mode(1);
        let mut file = self
            .directory
            .open_with(self.path.file_name, &options)
            .map_err(write_error)?;
        if !self.matches_displaced(&file)? || file.metadata().map_err(write_error)?.nlink() != 1 {
            return Err(Self::changed());
        }

        if let Err(error) = overwrite(&mut file, bytes) {
            overwrite(&mut file, &self.bytes).map_err(write_error)?;
            return Err(write_error(error));
        }

        Ok(())
    }
}
