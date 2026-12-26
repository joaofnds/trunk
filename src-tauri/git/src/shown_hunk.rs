use serde::Deserialize;
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::diff::{Hunk, Origin};

/// The hunk at the time of the click. An editor can write during discard
/// confirmation, and distinct byte sequences can have identical display text.
#[derive(Debug, Clone, Deserialize, TS)]
pub struct ShownHunk {
    pub old_start: u32,
    pub fingerprint: String,
}

impl ShownHunk {
    /// An edit elsewhere can move the new side of the hunk. The old side
    /// distinguishes otherwise identical edits at different positions.
    #[must_use]
    pub fn matches(&self, hunk: &Hunk) -> bool {
        self.old_start == hunk.old_start && self.fingerprint == hunk_fingerprint(hunk)
    }
}

/// Cover the raw lines in patch order before decoding them for display. Frame
/// each line separately so no two ways of splitting the same bytes compare equal.
#[must_use]
pub fn hunk_fingerprint(hunk: &Hunk) -> String {
    let mut hash = Sha256::new();
    // Git paths are nonempty and cannot contain NUL. The mode distinguishes
    // regular files from links with identical text.
    for side in [&hunk.old_file, &hunk.new_file] {
        if let Some(file) = side {
            hash.update(file.mode.to_le_bytes());
            hash.update(&file.path);
        }
        hash.update([0]);
    }

    for line in &hunk.lines {
        hash.update([match line.origin {
            Origin::Add => b'+',
            Origin::Delete => b'-',
            Origin::Context => b' ',
            Origin::NoNewline => b'\\',
        }]);
        hash.update((line.content.len() as u64).to_le_bytes());
        hash.update(&line.content);
    }
    format!("{:x}", hash.finalize())
}

#[cfg(test)]
mod tests;
