use std::ffi::OsStr;
use std::io;
use std::os::windows::io::AsRawHandle;

use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, File, Metadata, OpenOptions, OpenOptionsExt};
use git2::Repository;
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_GENERIC_READ, FILE_SHARE_DELETE, FILE_SHARE_READ, FileDispositionInfo,
    SetFileInformationByHandle,
};

use super::Entry;
use crate::error::TrunkError;
use crate::staging::discard::directories::open_parent;
use crate::staging::discard::failed;
use crate::staging::discard::same_file::{hash_file, raw_blob, same_file};
use crate::staging::selected_lines::stale_hunk;

impl Entry<'_> {
    pub(super) fn remove(self, repo: &Repository, blob: [u8; 32]) -> Result<(), TrunkError> {
        // Deny competing writers and renames. Delete through the verified
        // handle so there is no second lookup of a replaceable name.
        let mut options = stable_read_options();
        options.access_mode(FILE_GENERIC_READ | DELETE);
        let parent = open_parent(repo, self.path).map_err(failed)?;
        let file = parent.open_with(self.name, &options).map_err(failed)?;
        if !same_file(&self.before, &file.metadata().map_err(failed)?) {
            return Err(stale_hunk(self.path.as_os_str().as_encoded_bytes()));
        }

        drop(self.reader);
        let current = if self.before.is_symlink() {
            raw_blob(&parent, self.name, &self.before)
        } else {
            hash_file(&file, self.before.len())
        };
        if current.ok() != Some(blob) {
            return Err(stale_hunk(self.path.as_os_str().as_encoded_bytes()));
        }

        let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
        let size = u32::try_from(size_of::<FILE_DISPOSITION_INFO>())
            .expect("a struct of one flag is a few bytes");
        // SAFETY: the handle stays open and the pointer and size describe
        // the live FILE_DISPOSITION_INFO for this synchronous call.
        let ok = unsafe {
            SetFileInformationByHandle(
                file.as_raw_handle(),
                FileDispositionInfo,
                std::ptr::from_ref(&disposition).cast(),
                size,
            )
        };
        if ok == 0 {
            return Err(failed(io::Error::last_os_error()));
        }

        Ok(())
    }
}

/// `name` held open until the verified deletion handle takes over, refusing writers
/// meanwhile, because Windows timestamps alone cannot tell two saves of equal length
/// apart. The deletion handle's open requires that this one share deletion.
pub(super) fn hold_open(parent: &Dir, name: &OsStr) -> Result<(File, Metadata), TrunkError> {
    let mut options = stable_read_options();
    options.share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE);
    let file = parent.open_with(name, &options).map_err(failed)?;
    let metadata = file.metadata().map_err(failed)?;

    Ok((file, metadata))
}

fn stable_read_options() -> OpenOptions {
    // Open the link itself even when it points at a directory.
    let mut options = OpenOptions::new();
    options
        .read(true)
        .follow(FollowSymlinks::No)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS);

    options
}
