//! The private directory in a worktree's Git directory that keeps each file an edit
//! displaced.

use crate::error::{Code, TrunkError};
use crate::macos_metadata::{privatize_new_directory, verify_private_directory};
use cap_fs_ext::DirExt;
use cap_std::fs::{Dir, DirBuilder, DirBuilderExt, File, MetadataExt, OpenOptions, OpenOptionsExt};
use std::io::{self, Write};
use std::path::PathBuf;

use super::write_error;

/// The displaced file's name in its entry, and the edit's own until the two are
/// exchanged.
pub(super) const ORIGINAL: &str = "original";
/// The name there of the file's path in the worktree.
const PATH: &str = "path";

/// One displaced file's entry in the store.
pub(super) struct Recovery {
    pub(super) entry: Dir,
    /// Where the displaced file is, as a user is told.
    pub(super) original: PathBuf,
}

impl Recovery {
    /// A new entry, on the volume of `directory`, since only there can the two files
    /// be exchanged.
    pub(super) fn create(repo: &git2::Repository, directory: &Dir) -> Result<Self, TrunkError> {
        let git_dir = Dir::open_ambient_dir(repo.path(), cap_std::ambient_authority())
            .map_err(write_error)?;
        if git_dir.dir_metadata().map_err(write_error)?.dev()
            != directory.dir_metadata().map_err(write_error)?.dev()
        {
            return Err(TrunkError::new(
                Code::MergeRecoveryVolume,
                "The working file and Git directory are on different volumes. Copy your draft, save it in your editor, then stage this file in Trunk.",
            ));
        }

        let store_path = repo.path().join(store_name());
        let store = open_store(&git_dir).map_err(|error| {
            write_error(format!(
                "Could not open the private merge recovery directory {}: {error}",
                store_path.display()
            ))
        })?;
        let (id, entry) = create_entry(&store).map_err(write_error)?;

        Ok(Self {
            entry,
            original: store_path.join(id).join(ORIGINAL),
        })
    }

    pub(super) fn record_path(&self, path: &str) -> io::Result<()> {
        let mut manifest = new_file(&self.entry, PATH)?;
        manifest.write_all(path.as_bytes())?;

        manifest.sync_all()
    }

    /// Remove an entry that holds no displaced file.
    pub(super) fn discard(self) {
        let _ = self.entry.remove_file(ORIGINAL);
        let _ = self.entry.remove_file(PATH);
        let _ = self.entry.remove_open_dir();
    }
}

pub(super) fn new_file(dir: &Dir, name: &str) -> io::Result<File> {
    dir.open_with(
        name,
        OpenOptions::new().write(true).create_new(true).mode(0o600),
    )
}

/// The store's name, one for each user, since only its owner may read it.
pub(super) fn store_name() -> String {
    format!("trunk-merge-recovery-{}", unsafe { libc::geteuid() })
}

fn open_store(parent: &Dir) -> io::Result<Dir> {
    let name = store_name();
    match parent.create_dir_with(&name, DirBuilder::new().mode(0o700)) {
        Ok(()) => open_new_private_dir(parent, &name),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => open_private_dir(parent, &name),
        Err(e) => Err(e),
    }
}

fn create_entry(store: &Dir) -> io::Result<(String, Dir)> {
    loop {
        // IDs are reserved by mkdir. A collision never reuses a previous entry.
        let (high, low) = unsafe { (libc::arc4random(), libc::arc4random()) };
        let id = format!("{high:08x}{low:08x}");
        match store.create_dir_with(&id, DirBuilder::new().mode(0o700)) {
            Ok(()) => {
                let dir = open_new_private_dir(store, &id)?;
                return Ok((id, dir));
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e),
        }
    }
}

fn open_new_private_dir(parent: &Dir, name: &str) -> io::Result<Dir> {
    let file = parent.open_dir_nofollow(name)?.into_std_file();
    privatize_new_directory(&file)?;

    Ok(Dir::from_std_file(file))
}

fn open_private_dir(parent: &Dir, name: &str) -> io::Result<Dir> {
    let file = parent.open_dir_nofollow(name)?.into_std_file();
    verify_private_directory(&file)?;

    Ok(Dir::from_std_file(file))
}
