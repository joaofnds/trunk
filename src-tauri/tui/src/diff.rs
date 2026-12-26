use std::borrow::Cow;

use git2::{Diff, Patch, Repository};
use trunk_git::diff::{
    DiffRequestOptions, Hunk, commit_diff, file_indices, hunks_of, staged_diff, unstaged_view_diff,
    workdir_diff_opts,
};
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
use trunk_git::head;
use trunk_git::working_tree_diff::tree_to_working_tree;

use crate::detail::{Changeset, Group};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileDiff {
    pub binary: bool,
    pub hunks: Vec<Hunk>,
}

impl FileDiff {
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

    #[must_use]
    pub fn rows(&self) -> usize {
        self.hunks.iter().map(|hunk| 1 + hunk.lines.len()).sum()
    }

    #[must_use]
    pub fn hunk_at(&self, row: usize) -> Option<&Hunk> {
        self.hunks
            .iter()
            .zip(self.hunk_starts())
            .find(|(hunk, start)| (*start..=start + hunk.lines.len()).contains(&row))
            .map(|(hunk, _)| hunk)
    }

    #[must_use]
    pub fn new_line_at(&self, row: usize) -> Option<u32> {
        let new_lines = self.hunks.iter().flat_map(|hunk| {
            let header = None;
            std::iter::once(header).chain(hunk.lines.iter().map(|line| line.new_lineno))
        });

        new_lines.skip(row).flatten().next()
    }
}

#[must_use]
pub(crate) fn text(bytes: &[u8]) -> Cow<'_, str> {
    match String::from_utf8_lossy(bytes) {
        Cow::Borrowed(text) => Cow::Borrowed(text.trim_matches(['\n', '\r'])),
        Cow::Owned(text) => Cow::Owned(text.trim_matches(['\n', '\r']).to_owned()),
    }
}

/// # Errors
///
/// Returns the git error when the diff or the file's patch will not build.
pub(crate) fn read(
    repo: &Repository,
    changeset: &Changeset,
    file_path: &GitPath,
) -> Result<FileDiff, TrunkError> {
    let diff = diff_of(repo, changeset, file_path)?;
    let mut file = FileDiff::default();
    for index in file_indices(&diff, file_path.as_bytes()) {
        if let Some(patch) = Patch::from_diff(&diff, index)? {
            // The delta learns it is binary only once the patch has loaded its content.
            let delta = patch.delta();
            file.binary |= delta.old_file().is_binary() || delta.new_file().is_binary();
            file.hunks.extend(hunks_of(&patch)?);
        }
    }

    Ok(file)
}

/// The options the working tree's diffs are shown with, which staging a shown hunk
/// builds its diff with too.
#[must_use]
pub(crate) fn view_options() -> DiffRequestOptions {
    DiffRequestOptions::default()
}

fn diff_of<'r>(
    repo: &'r Repository,
    changeset: &Changeset,
    file_path: &GitPath,
) -> Result<Diff<'r>, TrunkError> {
    match changeset {
        Changeset::Commit(oid) => commit_diff(
            repo,
            &repo.find_commit(oid.oid())?,
            &DiffRequestOptions::default(),
        ),
        Changeset::Uncommitted(Group::Conflicted) => tree_to_working_tree(
            repo,
            head::tree(repo)?.as_ref(),
            &mut workdir_diff_opts(file_path.as_bytes()),
        ),
        Changeset::Uncommitted(Group::Unstaged) => {
            unstaged_view_diff(repo, file_path.as_bytes(), &view_options())
        }
        Changeset::Uncommitted(Group::Staged) => staged_diff(repo, &view_options()),
    }
}

#[cfg(test)]
mod tests;
