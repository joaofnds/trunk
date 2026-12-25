use std::fs::{File, OpenOptions};
use std::path::PathBuf;

use git2::Repository;

use crate::common::fifo::make_fifo;

/// A pipe in place of a remote branch's log, which a fetch writes while it holds the
/// branch's lock. The fetch waits there until the log is opened to be read.
pub(crate) struct PipedLog {
    path: PathBuf,
}

impl PipedLog {
    pub(crate) fn of(repo: &Repository, branch: &str) -> Self {
        let path = repo.path().join("logs/refs/remotes/origin").join(branch);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);
        make_fifo(&path);

        Self { path }
    }

    pub(crate) fn wait_until_written(&self) {
        let written = std::fs::read_to_string(&self.path).unwrap();
        assert_ne!(written, "");
    }

    /// Lets the fetch write while what this returns is held, whether or not it still runs.
    pub(crate) fn takes_writes(&self) -> File {
        OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.path)
            .unwrap()
    }
}
