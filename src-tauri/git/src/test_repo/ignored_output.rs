use std::path::PathBuf;

use git2::Repository;
use tempfile::TempDir;

use super::{commit_files, fixture};

/// A repository that ignores `target/` and commits `src.rs`, with its canonical root.
///
/// # Panics
///
/// When the temporary directory or a write to it fails.
#[must_use]
pub fn ignoring_target() -> (TempDir, Repository, PathBuf) {
    let (dir, repo) = fixture();
    commit_files(
        &repo,
        &[
            (".gitignore", Some("target/\n")),
            ("src.rs", Some("fn main() {}\n")),
        ],
    );
    let root = dir.path().canonicalize().unwrap();

    (dir, repo, root)
}
