use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use trunk_git::diff::{Hunk, Origin};
pub(crate) use trunk_git::repository::display_git_path;
use trunk_git::types::RefLabel;

// CRITICAL: All fields use owned types (String, Vec, i64, u32, usize, bool, Option<T>).
// NO git2 types (Commit<'repo>, Diff<'repo>, etc.), because those carry lifetimes and cannot
// be stored.
// Every git2 access converts immediately into one of these before it leaves a command.

#[derive(Debug, Serialize, Clone)]
pub struct StashEntry {
    pub index: usize,
    pub name: String,
    pub short_name: String,
    pub oid: String,
    pub parent_oid: Option<String>,
}

// Per-commit (or WIP) diff size: insertions/deletions/files for the green-red bar
// in the graph's Diff column. Write-only DTO (Serialize, no Deserialize) like
// GraphCommit. Snake_case field names serialize as-is (no rename_all) to match the
// frontend DiffStat interface.
#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
pub struct DiffStat {
    pub insertions: usize,
    pub deletions: usize,
    pub files_changed: usize,
}

/// A local branch as its delete found it. An undo names the delete by `deletion`, and
/// the backend puts the branch back with the settings it kept under that number.
#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
pub struct DeletedBranch {
    pub deletion: u64,
    pub name: String,
    pub tip: String,
    /// Where HEAD was when the branch went, or None on an unborn HEAD. Undo takes the
    /// delete back before a commit only while HEAD is still here.
    pub head_oid: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct BranchInfo {
    pub name: String,
    pub is_head: bool,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub last_commit_timestamp: i64,
    /// The remote a remote-tracking branch belongs to, which may itself hold a "/".
    /// None for a local branch, and for a remote branch whose remote git2 cannot name.
    pub remote: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct RefsResponse {
    pub local: Vec<BranchInfo>,
    pub remote: Vec<BranchInfo>,
    pub tags: Vec<RefLabel>,
    pub stashes: Vec<StashEntry>,
}

#[derive(Debug, Serialize, Clone)]
pub enum FileStatusType {
    New,
    Modified,
    Deleted,
    Renamed,
    Typechange,
    Conflicted,
}

/// One file in the working-tree status. `old_path` names where a renamed file
/// came from and is `None` for every other status, mirroring `FileDiff` — the
/// file lists render both from the same shape.
#[derive(Debug, Serialize, Clone)]
pub struct FileStatus {
    pub path: String,
    pub old_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_bytes: Option<Vec<u8>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old_path_bytes: Option<Vec<u8>>,
    pub status: FileStatusType,
    pub is_binary: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_take_sides: Option<bool>,
}

#[derive(Debug, Serialize, Clone)]
pub struct WorkingTreeStatus {
    pub unstaged: Vec<FileStatus>,
    pub staged: Vec<FileStatus>,
    pub conflicted: Vec<FileStatus>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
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

#[derive(Debug, Serialize, Clone, Default)]
pub struct WordSpan {
    pub start: u32,
    pub end: u32,
    pub emphasized: bool,
}

#[derive(Debug, Serialize, Clone, Default, PartialEq, Eq)]
pub struct SyntaxToken {
    pub start: u32,
    pub end: u32,
    pub scope: &'static str,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct MergedSpan {
    pub start: u32,
    pub end: u32,
    pub syntax_class: String,
    pub emphasized: bool,
}

/// How the split view should seat a changed line relative to the other side, decided by
/// the run-level word diff.
///
/// `Partner` names the hunk-line index of the homologous opposite-side line; `Alone` is
/// a line the word diff decided has no counterpart; `Unknown` means no word diff ran
/// over the line's run. The verdict is per run: a run the word diff skipped is all
/// `Unknown` and the view pairs it positionally, as before the word diff existed.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinePairing {
    Partner {
        line: u32,
    },
    Alone,
    #[default]
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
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

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct DiffHunk {
    pub header: String,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    /// Present on the staged and unstaged hunks the user can act on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    pub lines: Vec<DiffLine>,
}

/// The hunk at the time of the click. An editor can write during discard
/// confirmation, and distinct byte sequences can have identical display text.
#[derive(Debug, Clone, Deserialize)]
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
pub(crate) fn hunk_fingerprint(hunk: &Hunk) -> String {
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

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub enum DiffStatus {
    Added,
    Deleted,
    Modified,
    Renamed,
    Copied,
    Untracked,
    Unknown,
}

/// An exact Git path at the JSON boundary. UTF-8 names travel as ordinary strings.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum GitPath {
    Text(String),
    Bytes(Vec<u8>),
}

impl AsRef<[u8]> for GitPath {
    fn as_ref(&self) -> &[u8] {
        match self {
            Self::Text(path) => path.as_bytes(),
            Self::Bytes(bytes) => bytes,
        }
    }
}

/// One file's place in a diff.
///
/// `path` is the new-side path, and for a delta libgit2's rename detection paired,
/// `old_path` names where the content came from; every other status leaves it `None`,
/// so a `Some` is the file list's signal to render one entry naming both paths.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct FileDiff {
    pub path: String,
    pub old_path: Option<String>,
    /// Populated only when a displayed name needs byte escapes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_bytes: Option<Vec<u8>>,
    #[serde(skip_serializing_if = "Option::is_none")]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeadCommitMessage {
    /// The commit the message belongs to. An amend names it, so that the commit
    /// replaced is the one the user was shown, not one that landed meanwhile.
    pub oid: String,
    pub subject: String,
    pub body: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct UndoResult {
    /// Where the undo left HEAD. A redo restores the undone commit onto this
    /// position and nowhere else: replayed after a checkout, a reset or a new
    /// commit it would move the branch off that history, so the caller carries
    /// this to tell the two apart.
    pub head_oid: String,
    /// The commit the undo took back. Redo moves the branch back to it, so the
    /// same commit returns rather than a new one built from today's index.
    pub undone_oid: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct CommitDetail {
    pub oid: String,
    pub short_oid: String,
    pub summary: String,
    pub body: Option<String>,
    /// The whole message as written, which `summary` and `body` reshape for display.
    pub message: String,
    pub author_name: String,
    pub author_email: String,
    pub author_timestamp: i64,
    pub committer_name: String,
    pub committer_email: String,
    pub committer_timestamp: i64,
    pub parent_oids: Vec<String>,
    /// The commit is a stash entry, whose own commits record who stashed the changes
    /// and when rather than who wrote them.
    pub is_stash: bool,
}

#[derive(Debug, Serialize, Clone)]
pub enum OperationType {
    None,
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

#[derive(Debug, Serialize, Clone)]
pub struct OperationInfo {
    pub op_type: OperationType,
    pub source_branch: Option<String>,
    pub target_branch: Option<String>,
    /// The full oid a rebase replays onto, whether or not a branch names it.
    pub onto_oid: Option<String>,
    pub progress: Option<String>,
    pub rebase_message: Option<String>,
    /// The commit a cherry-pick applies or a revert undoes. None for a merge or a rebase.
    pub commit: Option<OperationCommit>,
}

/// A commit an operation in progress is applying, as its banner names it.
#[derive(Debug, Serialize, Clone)]
pub struct OperationCommit {
    pub oid: String,
    pub summary: String,
}

/// Decorated merge editor lines, keyed by their one-based number in a pane.
pub type MergeLineSpans = std::collections::BTreeMap<usize, Vec<MergedSpan>>;

/// For each refined conflict, the Incoming partner of each Current line.
pub type MergePartners = std::collections::BTreeMap<usize, Vec<Option<usize>>>;

#[derive(Debug, Default, Serialize, Clone)]
pub struct MergePresentation {
    #[serde(skip_serializing_if = "MergePartners::is_empty")]
    pub conflict_partners: MergePartners,
    #[serde(skip_serializing_if = "MergeLineSpans::is_empty")]
    pub ours_spans: MergeLineSpans,
    #[serde(skip_serializing_if = "MergeLineSpans::is_empty")]
    pub theirs_spans: MergeLineSpans,
}

#[derive(Debug, Serialize, Clone)]
pub struct MergeSides {
    #[serde(flatten)]
    pub presentation: MergePresentation,
    pub revision: String,
    pub base_oid: Option<String>,
    pub current_label: Option<String>,
    pub incoming_label: Option<String>,
    pub regions: Vec<trunk_git::conflicted_file::MergeRegion>,
}

#[derive(Debug, Serialize, Clone)]
pub struct RebaseTodoItem {
    pub oid: String,
    pub short_oid: String,
    pub summary: String,
    pub author_name: String,
    pub author_timestamp: i64,
}

#[cfg(test)]
mod shown_hunk_tests {
    use super::*;
    use trunk_git::diff::Line;

    fn line(origin: Origin, content: &str) -> Line {
        Line {
            origin,
            content: content.as_bytes().to_vec(),
            old_lineno: None,
            new_lineno: None,
        }
    }

    fn hunk(old_start: u32, lines: Vec<Line>) -> Hunk {
        Hunk {
            old_file: None,
            new_file: None,
            header: Vec::new(),
            old_start,
            old_lines: 0,
            new_start: 0,
            new_lines: 0,
            lines,
        }
    }

    fn rewrite_at(old_start: u32) -> Hunk {
        hunk(
            old_start,
            vec![
                line(Origin::Context, "before\n"),
                line(Origin::Delete, "old\n"),
                line(Origin::Add, "new\n"),
            ],
        )
    }

    fn shown(hunk: &Hunk) -> ShownHunk {
        ShownHunk {
            old_start: hunk.old_start,
            fingerprint: hunk_fingerprint(hunk),
        }
    }

    #[test]
    fn a_hunk_matches_the_one_the_view_showed() {
        assert!(shown(&rewrite_at(20)).matches(&rewrite_at(20)));
    }

    #[test]
    fn the_same_lines_at_another_old_start_do_not_match() {
        assert!(!shown(&rewrite_at(20)).matches(&rewrite_at(21)));
    }

    #[test]
    fn a_hunk_holding_more_lines_than_shown_does_not_match() {
        let mut fewer = rewrite_at(20);
        fewer.lines.pop();

        assert!(!shown(&fewer).matches(&rewrite_at(20)));
    }

    #[test]
    fn a_line_whose_origin_changed_does_not_match() {
        let mut flipped = rewrite_at(20);
        flipped.lines[1].origin = Origin::Context;

        assert!(!shown(&flipped).matches(&rewrite_at(20)));
    }

    #[test]
    fn a_line_whose_content_changed_does_not_match() {
        let mut rewritten = rewrite_at(20);
        rewritten.lines[2].content = b"newer\n".to_vec();

        assert!(!shown(&rewritten).matches(&rewrite_at(20)));
    }
}
