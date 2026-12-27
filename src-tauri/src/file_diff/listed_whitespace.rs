use std::collections::HashMap;
use std::num::NonZeroUsize;

use git2::{Delta, Diff, Patch, Repository};
use trunk_git::diff::{DiffRequestOptions, hunks_of, staged_diff, unstaged_diff_of};
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
use trunk_git::status::{Change, ChangedFile};

use super::side_content::{DiffSource, side_content};

pub(crate) type HiddenWhitespace = HashMap<GitPath, NonZeroUsize>;

pub(crate) fn hidden_in_unstaged(
    repo: &Repository,
    files: &[ChangedFile],
) -> Result<HiddenWhitespace, TrunkError> {
    let edited: Vec<&GitPath> = edited(files).map(|file| &file.path).collect();
    if edited.is_empty() {
        return Ok(HiddenWhitespace::new());
    }

    let diff = unstaged_diff_of(repo, &edited, &ignoring_whitespace())?;

    hidden_in(repo, &diff, DiffSource::Unstaged)
}

pub(crate) fn hidden_in_staged(
    repo: &Repository,
    files: &[ChangedFile],
) -> Result<HiddenWhitespace, TrunkError> {
    if edited(files).next().is_none() {
        return Ok(HiddenWhitespace::new());
    }

    let diff = staged_diff(repo, &ignoring_whitespace())?;

    hidden_in(repo, &diff, DiffSource::Staged)
}

/// Any other change has one side alone, so its diff has no line to leave out.
fn edited(files: &[ChangedFile]) -> impl Iterator<Item = &ChangedFile> {
    files
        .iter()
        .filter(|file| matches!(file.change, Change::Modified | Change::Renamed))
}

fn ignoring_whitespace() -> DiffRequestOptions {
    DiffRequestOptions {
        ignore_whitespace: true,
        ..DiffRequestOptions::default()
    }
}

fn hidden_in(
    repo: &Repository,
    diff: &Diff<'_>,
    source: DiffSource,
) -> Result<HiddenWhitespace, TrunkError> {
    let mut hidden = HiddenWhitespace::new();
    for (index, delta) in diff.deltas().enumerate() {
        let Some(path) = delta.new_file().path_bytes() else {
            continue;
        };

        if !matches!(delta.status(), Delta::Modified | Delta::Renamed) {
            continue;
        }

        let changes = changes_hidden(repo, diff, index, source)?;
        if let Some(changes) = NonZeroUsize::new(changes) {
            hidden.insert(path.into(), changes);
        }
    }

    Ok(hidden)
}

fn changes_hidden(
    repo: &Repository,
    diff: &Diff<'_>,
    index: usize,
    source: DiffSource,
) -> Result<usize, TrunkError> {
    let Some(patch) = Patch::from_diff(diff, index)? else {
        return Ok(0);
    };

    // Loading the patch fills in the binary flags and the worktree id.
    let delta = patch.delta();
    if delta.old_file().is_binary() || delta.new_file().is_binary() {
        return Ok(0);
    }

    let hunks = hunks_of(&patch)?;

    Ok(side_content(repo, &hunks, &delta, source).hidden_whitespace_changes(&hunks))
}
