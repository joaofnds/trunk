use std::path::Path;

use crate::remote::fixtures::remote::commit_files_on_remote;

/// A file name long enough that `git pull` writes about 200 bytes to stdout for
/// the file, in its diffstat line and its `create mode` line together.
pub(super) fn bulk_file(i: usize) -> String {
    format!("bulk-{i:05}-{}.txt", "x".repeat(90))
}

pub(super) fn commit_many_on_remote(bare: &Path, branch: &str, count: usize, message: &str) {
    let files: Vec<_> = (0..count)
        .map(|i| (bulk_file(i), format!("line {i}\n")))
        .collect();
    let files: Vec<_> = files
        .iter()
        .map(|(name, text)| (name.as_str(), Some(text.as_str())))
        .collect();

    commit_files_on_remote(bare, branch, &files, message);
}
