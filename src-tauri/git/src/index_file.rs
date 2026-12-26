use std::time::SystemTime;

use git2::Repository;

/// The index file of a repository as the file system describes it.
///
/// Git replaces the index whole on every write, renaming a new file over it, so a write
/// leaves another file in its place even when the size and the time of the last one stay.
#[derive(Debug, PartialEq, Eq)]
pub struct IndexFile {
    #[cfg(unix)]
    inode: u64,
    len: u64,
    modified: SystemTime,
}

impl IndexFile {
    /// The index file of `repo` now, or none when it is missing or will not tell.
    #[must_use]
    pub fn of(repo: &Repository) -> Option<Self> {
        let metadata = std::fs::metadata(repo.path().join("index")).ok()?;

        Some(Self {
            #[cfg(unix)]
            inode: std::os::unix::fs::MetadataExt::ino(&metadata),
            len: metadata.len(),
            modified: metadata.modified().ok()?,
        })
    }
}
