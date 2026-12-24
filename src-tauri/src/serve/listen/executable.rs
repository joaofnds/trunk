//! The program a listener runs, and whether an update replaced it.

use std::path::{Path, PathBuf};

/// The program a listener runs, and how it was when the listener started, so an
/// update that replaces it can be told.
pub(crate) struct Executable {
    path: PathBuf,
    identity: Option<Identity>,
}

/// What tells one file at a path from another put there in its place.
#[derive(PartialEq, Eq)]
struct Identity {
    device: u64,
    inode: u64,
    modified: (i64, i64),
}

impl Executable {
    pub(super) fn now() -> std::io::Result<Self> {
        let path = std::env::current_exe()?;
        let identity = Identity::of(&path);

        Ok(Self { path, identity })
    }

    /// Whether another program now stands at the path this one started from. A path
    /// that holds nothing, as when the app was moved to the Bin, is no update to
    /// start.
    pub(crate) fn is_replaced(&self) -> bool {
        Identity::of(&self.path).is_some_and(|now| self.identity.as_ref() != Some(&now))
    }

    /// Run the program now at the path, with the arguments and environment this
    /// one had, in this process. Returns only why it could not.
    pub(crate) fn replace_this_process(&self) -> std::io::Error {
        use std::os::unix::process::CommandExt;

        std::process::Command::new(&self.path)
            .args(std::env::args_os().skip(1))
            .exec()
    }
}

impl Identity {
    fn of(path: &Path) -> Option<Self> {
        use std::os::unix::fs::MetadataExt;

        let metadata = std::fs::metadata(path).ok()?;
        Some(Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
        })
    }
}
