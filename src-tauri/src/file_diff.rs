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

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
pub enum DiffStatus {
    Added,
    Deleted,
    Modified,
    Renamed,
    /// New to git as well as to the diff, so discarding it deletes the only copy.
    Untracked,
    Typechange,
    Conflicted,
    Unknown,
}

impl DiffStatus {
    fn of(delta: git2::Delta) -> Self {
        if delta == git2::Delta::Untracked {
            return Self::Untracked;
        }

        Change::of(delta).map_or(Self::Unknown, Self::from)
    }
}

impl From<Change> for DiffStatus {
    fn from(change: Change) -> Self {
        match change {
            Change::New => Self::Added,
            Change::Modified => Self::Modified,
            Change::Deleted => Self::Deleted,
            Change::Renamed => Self::Renamed,
            Change::Typechange => Self::Typechange,
            Change::Conflicted => Self::Conflicted,
        }
    }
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
    pub status: DiffStatus,
    pub is_binary: bool,
    /// `None` on a side that holds no file, and on both sides of a current file's text.
    pub old_size: Option<u64>,
    pub new_size: Option<u64>,
    /// `None` where the size is, and on a working-tree side git has not hashed.
    pub old_id: Option<String>,
    pub new_id: Option<String>,
    pub hunks: Vec<DiffHunk>,
}
