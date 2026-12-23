//! One changed file's diff, as the GUI's view reads it with trunk-git.

use std::borrow::Cow;

use git2::{Diff, Patch, Repository};
use trunk_git::diff::{
    DiffRequestOptions, Hunk, commit_diff, file_index, hunks_of, staged_diff, unstaged_view_diff,
    workdir_diff_opts,
};
use trunk_git::error::TrunkError;
use trunk_git::head;
use trunk_git::working_tree_diff::tree_to_working_tree;

use crate::detail::{Changeset, RepoPath};

/// A file's hunks, or none for a binary file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileDiff {
    pub binary: bool,
    pub hunks: Vec<Hunk>,
}

impl FileDiff {
    /// The line each hunk starts on, as the diff is drawn: each hunk's header, then its
    /// lines.
    #[must_use]
    pub fn hunk_starts(&self) -> Vec<usize> {
        let mut starts = Vec::with_capacity(self.hunks.len());
        let mut line = 0;
        for hunk in &self.hunks {
            starts.push(line);
            line += 1 + hunk.lines.len();
        }

        starts
    }

    /// How many rows the diff is drawn in: each hunk's header, then its lines.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.hunks.iter().map(|hunk| 1 + hunk.lines.len()).sum()
    }

    /// The hunk whose header or lines, as the diff is drawn, are on `row`: none past the
    /// last.
    #[must_use]
    pub fn hunk_at(&self, row: usize) -> Option<&Hunk> {
        self.hunks
            .iter()
            .zip(self.hunk_starts())
            .find(|(hunk, start)| (*start..=start + hunk.lines.len()).contains(&row))
            .map(|(hunk, _)| hunk)
    }

    /// The line of the file as it is now that the diff shows first from `row` down, as
    /// the diff is drawn: none when no row from there has one.
    #[must_use]
    pub fn new_line_at(&self, row: usize) -> Option<u32> {
        let new_lines = self.hunks.iter().flat_map(|hunk| {
            let header = None;
            std::iter::once(header).chain(hunk.lines.iter().map(|line| line.new_lineno))
        });

        new_lines.skip(row).flatten().next()
    }
}

/// A line or a hunk header to read: without its line ending, with each byte sequence
/// that is not UTF-8 drawn as U+FFFD.
#[must_use]
pub fn text(bytes: &[u8]) -> Cow<'_, str> {
    match String::from_utf8_lossy(bytes) {
        Cow::Borrowed(text) => Cow::Borrowed(text.trim_matches(['\n', '\r'])),
        Cow::Owned(text) => Cow::Owned(text.trim_matches(['\n', '\r']).to_owned()),
    }
}

/// The diff of the file at `file_path` in `changeset`. A path the changeset did not
/// change has no hunks.
///
/// # Errors
///
/// Returns the git error when the diff or the file's patch will not build.
pub fn read(
    repo: &Repository,
    changeset: &Changeset,
    file_path: &RepoPath,
) -> Result<FileDiff, TrunkError> {
    let diff = diff_of(repo, changeset, file_path)?;

    patch_of(&diff, file_path)?.map_or_else(|| Ok(FileDiff::default()), |patch| file_diff(&patch))
}

/// The patch of the file at `file_path` in `diff`; none when `diff` did not change it.
fn patch_of<'r>(diff: &Diff<'r>, file_path: &RepoPath) -> Result<Option<Patch<'r>>, TrunkError> {
    match file_index(diff, file_path.as_bytes()) {
        Some(index) => Ok(Patch::from_diff(diff, index)?),
        None => Ok(None),
    }
}

/// The hunks `patch` holds, or none for a binary file.
fn file_diff(patch: &Patch<'_>) -> Result<FileDiff, TrunkError> {
    // The delta learns it is binary only once the patch has loaded its content.
    let delta = patch.delta();
    let binary = delta.old_file().is_binary() || delta.new_file().is_binary();

    Ok(FileDiff {
        binary,
        hunks: hunks_of(patch)?,
    })
}

/// The options the working tree's diffs are shown with, which staging a shown hunk
/// builds its diff with too.
#[must_use]
pub(crate) fn view_options() -> DiffRequestOptions {
    DiffRequestOptions::default()
}

/// The diff `changeset` shows the file at `file_path` in, as the GUI's view builds it
/// with the view's options.
fn diff_of<'r>(
    repo: &'r Repository,
    changeset: &Changeset,
    file_path: &RepoPath,
) -> Result<Diff<'r>, TrunkError> {
    match changeset {
        Changeset::Commit(oid) => commit_diff(
            repo,
            &repo.find_commit(*oid)?,
            &DiffRequestOptions::default(),
        ),
        Changeset::Conflicted => tree_to_working_tree(
            repo,
            head::tree(repo)?.as_ref(),
            &mut workdir_diff_opts(file_path.as_bytes()),
        ),
        Changeset::Unstaged => unstaged_view_diff(repo, file_path.as_bytes(), &view_options()),
        Changeset::Staged => staged_diff(repo, &view_options()),
    }
}

#[cfg(test)]
mod tests;
