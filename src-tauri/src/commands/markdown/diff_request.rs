use trunk_git::blob_reader::RevSpec;

use super::document::Document;
use crate::repo_path::RepoPath;

/// Which diff a window asks for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct MarkdownDiffRequest {
    pub repo_path: RepoPath,
    /// How the window that shows the rows names the repository, which every image
    /// URL in them carries. It is `repo_path` for a window on this machine. A
    /// window on another machine puts the machine in front, and asks its own Trunk
    /// for the image by that name.
    pub asset_repo: RepoPath,
    pub file_path: String,
    /// Where a renamed file was on the before side.
    pub old_path: Option<String>,
    pub before_rev: RevSpec,
    pub after_rev: RevSpec,
    /// Compare lines with all their whitespace removed, as `git diff -w` does.
    pub ignore_whitespace: bool,
    /// How far from a changed line a part of a changed table or list stays in hunk
    /// mode.
    pub context_lines: u32,
}

impl MarkdownDiffRequest {
    pub(super) fn before(&self) -> Document<'_> {
        Document {
            repo: &self.asset_repo,
            path: self.old_path.as_deref().unwrap_or(&self.file_path),
            rev: &self.before_rev,
        }
    }

    pub(super) fn after(&self) -> Document<'_> {
        Document {
            repo: &self.asset_repo,
            path: &self.file_path,
            rev: &self.after_rev,
        }
    }

    /// Whether both sides are commits, so the same request always has the same
    /// answer.
    pub(super) const fn is_between_commits(&self) -> bool {
        matches!(
            (&self.before_rev, &self.after_rev),
            (RevSpec::Commit { .. }, RevSpec::Commit { .. })
        )
    }
}
