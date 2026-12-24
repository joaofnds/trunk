//! The application crate's own Rust sources, for the suites that read them as text.
//!
//! Those suites include this file by path, because they need nothing else from `common`.

use std::path::{Path, PathBuf};

/// Every `.rs` file under `directory`, at any depth.
pub(crate) fn rust_sources(directory: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(rust_sources(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    files
}
