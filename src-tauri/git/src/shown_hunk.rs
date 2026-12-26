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
    #[must_use]
    pub fn of(hunk: &Hunk) -> Self {
        Self {
            old_start: hunk.old_start,
            fingerprint: fingerprint_of(hunk),
        }
    }

    /// An edit elsewhere usually moves only the new side of the hunk, since the
    /// working tree changes under an unstaged diff and the index under a staged
    /// one. The old side distinguishes otherwise identical edits at different
    /// positions, so an edit to it above the hunk makes the hunk another one.
    #[must_use]
    pub fn matches(&self, hunk: &Hunk) -> bool {
        self.old_start == hunk.old_start && self.fingerprint == fingerprint_of(hunk)
    }
}

/// Cover the raw lines in patch order before decoding them for display. Frame
/// each line separately so no two ways of splitting the same bytes compare equal.
fn fingerprint_of(hunk: &Hunk) -> String {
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
