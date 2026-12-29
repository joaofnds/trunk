use trunk_git::git_path::GitPath;
use trunk_git::rev_spec::RevSpec;

use super::document::Document;
use crate::repo_path::RepoPath;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct MarkdownDiffRequest {
    pub repo_path: RepoPath,
    /// Differs from `repo_path` for a window on another machine, which puts this machine in
    /// front and asks its own Trunk for each image by that name.
    pub asset_repo: RepoPath,
    pub file_path: GitPath,
    pub old_path: Option<GitPath>,
    pub before_rev: RevSpec,
    pub after_rev: RevSpec,
    pub ignore_whitespace: bool,
    pub context_lines: u32,
}

impl MarkdownDiffRequest {
    pub(super) fn before(&self) -> Document<'_> {
        Document {
            repo: &self.asset_repo,
            path: self.old_path.as_ref().unwrap_or(&self.file_path),
            rev: &self.before_rev,
        }
    }

    pub(super) const fn after(&self) -> Document<'_> {
        Document {
            repo: &self.asset_repo,
            path: &self.file_path,
            rev: &self.after_rev,
        }
    }

    pub(super) const fn is_between_commits(&self) -> bool {
        matches!(
            (&self.before_rev, &self.after_rev),
            (RevSpec::Commit { .. }, RevSpec::Commit { .. })
        )
    }
}
