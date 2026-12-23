//! Whether a file is still the one the discard was asked for.

use std::ffi::OsStr;
use std::io::{self, Read};

#[cfg(windows)]
use cap_fs_ext::MetadataExt;
#[cfg(unix)]
use cap_fs_ext::OpenOptionsSyncExt;
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
#[cfg(unix)]
use cap_std::fs::MetadataExt;
use cap_std::fs::{Dir, File, Metadata, OpenOptions};
use sha2::{Digest, Sha256};

pub(super) fn same_file(first: &Metadata, second: &Metadata) -> bool {
    first.dev() == second.dev()
        && first.ino() == second.ino()
        && first.len() == second.len()
        && first.file_type() == second.file_type()
        && first.permissions() == second.permissions()
        && first.modified().ok() == second.modified().ok()
}

pub(super) fn stable_during_diff(first: &Metadata, second: &Metadata) -> bool {
    #[cfg(unix)]
    if (first.ctime(), first.ctime_nsec()) != (second.ctime(), second.ctime_nsec()) {
        return false;
    }

    same_file(first, second)
}

pub(super) fn raw_blob(parent: &Dir, name: &OsStr, expected: &Metadata) -> io::Result<[u8; 32]> {
    let metadata = parent.symlink_metadata(name)?;
    if !same_file(expected, &metadata) {
        return Err(file_changed());
    }

    if metadata.is_symlink() {
        let target = parent.read_link_contents(name)?;
        return Ok(Sha256::digest(target.as_os_str().as_encoded_bytes()).into());
    }

    hash_file(open_regular(parent, name, expected)?, expected.len())
}

pub(super) fn open_regular(parent: &Dir, name: &OsStr, expected: &Metadata) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(unix)]
    options.nonblock(true);

    let file = parent.open_with(name, &options)?;
    if !expected.is_file() || !same_file(expected, &file.metadata()?) {
        return Err(file_changed());
    }

    Ok(file)
}

pub(super) fn hash_file(file: impl Read, len: u64) -> io::Result<[u8; 32]> {
    let mut digest = Sha256::new();
    if io::copy(&mut file.take(len.saturating_add(1)), &mut digest)? != len {
        return Err(file_changed());
    }

    Ok(digest.finalize().into())
}

fn file_changed() -> io::Error {
    io::Error::other("File changed during discard")
}
