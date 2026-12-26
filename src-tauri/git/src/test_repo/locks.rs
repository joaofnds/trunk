use std::fs;
use std::path::PathBuf;

use super::TestRepository;

/// A file of the repository's own that another git is writing, until this drops.
#[must_use]
pub(crate) struct HeldLock(PathBuf);

impl Drop for HeldLock {
    fn drop(&mut self) {
        fs::remove_file(&self.0).unwrap();
    }
}

impl TestRepository {
    pub(crate) fn hold_config(&self) -> HeldLock {
        self.hold_lock("config")
    }

    pub(crate) fn hold_branch(&self, name: &str) -> HeldLock {
        self.hold_lock(&format!("refs/heads/{name}"))
    }

    fn hold_lock(&self, file: &str) -> HeldLock {
        let lock = self.repo().commondir().join(format!("{file}.lock"));
        fs::write(&lock, "").unwrap();

        HeldLock(lock)
    }
}
