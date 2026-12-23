//! A file's diff as the views receive it.

mod commit;
mod comparison;
mod current_file;
mod delta;
mod highlighting;
mod side_content;
mod working_tree;

use serde::{Deserialize, Serialize};
use trunk_git::diff::Origin;
use trunk_git::status::Change;
use ts_rs::TS;

use crate::syntax::MergedSpan;

pub use commit::{commit_file, commit_files, file_version};
pub use comparison::Comparison;
pub use current_file::{CurrentSourceCache, current_file_diff};
pub use highlighting::enrich_file_diffs;
pub use side_content::SideContent;
pub use working_tree::{staged_file, unstaged_diff_for_highlighting, unstaged_file};

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
pub enum DiffOrigin {
    Context,
    Add,
    Delete,
    /// git's "\ No newline at end of file" marker. It annotates the line above
    /// it rather than being a line of either side, so it carries no line numbers
    /// and no side of the split view seats it.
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

/// How the split view should seat a changed line relative to the other side, decided by
/// the run-level word diff.
///
/// `Partner` names the hunk-line index of the homologous opposite-side line; `Alone` is
/// a line the word diff decided has no counterpart; `Unknown` means no word diff ran
/// over the line's run. The verdict is per run: a run the word diff skipped is all
/// `Unknown` and the view pairs it positionally, as before the word diff existed.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinePairing {
    Partner {
        line: u32,
    },
    Alone,
    #[default]
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub struct DiffLine {
    pub origin: DiffOrigin,
    pub content: String,
    pub old_lineno: Option<u32>,
    pub new_lineno: Option<u32>,
    /// Offsets in UTF-16 code units, not bytes: the frontend renders with
    /// `content.slice(start, end)`, so `merged_spans_to_utf16` converts at the
    /// enrich boundary. Rust-side span math elsewhere stays byte-based.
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
    /// Present on the staged and unstaged hunks the user can act on.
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
    /// No change, as in a file shown whole.
    Unknown,
}

impl DiffStatus {
    fn of(delta: git2::Delta) -> Self {
        if delta == git2::Delta::Untracked {
            return Self::Untracked;
        }

        match Change::of(delta) {
            Some(Change::New) => Self::Added,
            Some(Change::Modified) => Self::Modified,
            Some(Change::Deleted) => Self::Deleted,
            Some(Change::Renamed) => Self::Renamed,
            Some(Change::Typechange) => Self::Typechange,
            Some(Change::Conflicted) => Self::Conflicted,
            None => Self::Unknown,
        }
    }
}

/// One file's place in a diff.
///
/// `path` is the new-side path, and for a delta libgit2's rename detection paired,
/// `old_path` names where the content came from; every other status leaves it `None`,
/// so a `Some` is the file list's signal to render one entry naming both paths.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub struct FileDiff {
    pub path: String,
    pub old_path: Option<String>,
    /// Populated only when a displayed name needs byte escapes.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path_bytes: Option<Vec<u8>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub old_path_bytes: Option<Vec<u8>>,
    pub status: DiffStatus,
    pub is_binary: bool,
    /// The file's size in bytes on each side. `None` on a side where the file
    /// does not exist, so an added file has no `old_size`, and on both sides of
    /// a commit's file list, which reads no content.
    pub old_size: Option<u64>,
    pub new_size: Option<u64>,
    /// The git blob id of the file's content on each side, so a reader can tell
    /// two versions apart without their bytes. `None` where the size is, and on
    /// a working-tree side libgit2 has not hashed.
    pub old_id: Option<String>,
    pub new_id: Option<String>,
    pub hunks: Vec<DiffHunk>,
}
