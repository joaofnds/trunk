use std::path::{Path, PathBuf};
use std::process::Output;

use crate::common::serve::harness::ServeHarness;

pub(super) fn assert_refused(refused: &Output, harness: &ServeHarness) {
    let said = String::from_utf8_lossy(&refused.stderr);

    assert_eq!(refused.status.code(), Some(1), "{said}");
    assert!(said.contains("Set TRUNK_DATA_DIR"), "{said}");
    assert_eq!(files_named("reviews.db", harness.home()).len(), 0);
}

fn files_named(name: &str, under: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(under).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_named(name, &path));
        } else if path.file_name().is_some_and(|file| file == name) {
            found.push(path);
        }
    }

    found
}
