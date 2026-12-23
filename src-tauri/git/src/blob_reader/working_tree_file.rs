/// A working-tree file as every current-file reader sees it.
///
/// Binary by git's rule, or bytes git calls text, still undecoded. Every read
/// of a current file returns this, so no reader can take the bytes without
/// first meeting the question the current-file view answers with "binary".
#[derive(Debug, PartialEq, Eq)]
pub enum WorkingTreeFile {
    Binary { size: u64 },
    Text(Vec<u8>),
}

/// git's own heuristic: a NUL byte in the first 8000 bytes means binary.
const GIT_BINARY_PROBE_BYTES: usize = 8000;

impl WorkingTreeFile {
    pub(super) fn classify(bytes: Vec<u8>) -> Self {
        if is_binary(&bytes) {
            Self::Binary {
                size: bytes.len() as u64,
            }
        } else {
            Self::Text(bytes)
        }
    }
}

/// Text that the merge editor can display and save without changing its bytes.
#[must_use]
pub fn merge_text(bytes: &[u8]) -> Option<&str> {
    if is_binary(bytes) {
        return None;
    }
    std::str::from_utf8(bytes).ok()
}

/// Whether Git classifies the first bytes as binary.
#[must_use]
pub fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(GIT_BINARY_PROBE_BYTES).any(|b| *b == 0)
}
