mod commit;
mod comparison;
mod current_file;
mod delta;
mod highlighting;
mod side_content;
mod word_diff;
mod working_tree;

use serde::{Deserialize, Serialize};
use trunk_git::diff::Origin;
use trunk_git::object_id::ObjectId;
use trunk_git::status::Change;
use ts_rs::TS;

use crate::syntax::MergedSpan;
use crate::word_spans::LinePairing;

pub use commit::{commit_file, commit_files, file_version};
pub use comparison::Comparison;
pub(crate) use current_file::CurrentSourceCache;
pub use highlighting::enrich_file_diff;
pub use working_tree::{staged_file, unstaged_diff_for_highlighting, unstaged_file};

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
pub enum DiffOrigin {
    Context,
    Add,
    Delete,
    /// git's "\ No newline at end of file" marker annotates the line above it rather
    /// than being a line of either side, so it carries no line numbers.
    NoNewline,
}

impl From<Origin> for DiffOrigin {
    fn from(origin: Origin) -> Self {
        match origin {
            Origin::Add => Self::Add,
            Origin::Delete => Self::Delete,
            Origin::NoNewline => Self::NoNewline,
            Origin::Context => Self::Context,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub struct DiffLine {
    pub origin: DiffOrigin,
    pub content: String,
    pub old_lineno: Option<u32>,
    pub new_lineno: Option<u32>,
    /// UTF-16 code units, not bytes: the frontend renders with `content.slice(start,
    /// end)`.
    pub spans: Vec<MergedSpan>,
    #[serde(default)]
    pub pairing: LinePairing,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub struct DiffHunk {
    pub header: String,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fingerprint: Option<String>,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub struct FileDiff {
    pub path: String,
    pub old_path: Option<String>,
    /// Set only when a displayed name needs byte escapes.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path_bytes: Option<Vec<u8>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub old_path_bytes: Option<Vec<u8>>,
    /// `None` for a file shown whole, which shows no change.
    pub status: Option<Change>,
    /// Whether git holds no version of the file, so discarding it deletes the only copy.
    pub untracked: bool,
    pub is_binary: bool,
    /// `None` on a side that holds no file, and on both sides of a current file's text.
    pub old_size: Option<u64>,
    pub new_size: Option<u64>,
    /// `None` where the size is, and on a working-tree side git has not hashed.
    pub old_id: Option<ObjectId>,
    pub new_id: Option<ObjectId>,
    pub hunks: Vec<DiffHunk>,
}
