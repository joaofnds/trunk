#[derive(Debug, PartialEq, Eq)]
pub enum WorkingTreeFile {
    Binary { size: u64 },
    Text(Vec<u8>),
}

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
