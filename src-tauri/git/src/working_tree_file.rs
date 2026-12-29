mod edit;
mod resolution_file;
mod without_links;

use crate::widen;
pub use edit::WorkingTreeEdit;
pub use resolution_file::ResolutionFile;
pub(crate) use without_links::{
    BoundedRead, read_working_tree_bytes_or_link, read_working_tree_bytes_without_links,
};
pub use without_links::{
    read_tracked_working_tree_file, read_working_tree_file_without_links, working_tree_diff_source,
};

#[derive(Debug, PartialEq, Eq)]
pub enum WorkingTreeFile {
    Binary { size: u64 },
    Text(Vec<u8>),
}

const GIT_BINARY_PROBE_BYTES: usize = 8000;

impl WorkingTreeFile {
    fn classify(bytes: Vec<u8>) -> Self {
        if is_binary(&bytes) {
            Self::Binary {
                size: widen::size(bytes.len()),
            }
        } else {
            Self::Text(bytes)
        }
    }
}

#[must_use]
pub fn merge_text(bytes: &[u8]) -> Option<&str> {
    if is_binary(bytes) {
        return None;
    }

    std::str::from_utf8(bytes).ok()
}

#[must_use]
pub fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(GIT_BINARY_PROBE_BYTES).any(|b| *b == 0)
}

#[cfg(test)]
mod tests;
