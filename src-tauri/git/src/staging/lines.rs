mod index_edit;
mod outcome;
mod selected;

pub use outcome::LineActionOutcome;
pub(super) use selected::SelectedLines;

use git2::{Diff, DiffFile, Patch, Repository};

use super::{discard, user_converted};
use crate::diff::{
    DiffRequestOptions, Hunk, file_indices, hunks_of, staged_diff, unstaged_view_diff,
};
use crate::error::{Code, TrunkError};
use crate::file_mode;
use crate::git_path::{display_git_path, git_path};
use crate::write_gate;
use index_edit::IndexEdit;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineSelection<'a> {
    WholeHunk,
    /// Zero-based indices in the hunk, counting context and no-newline markers.
    Lines(&'a [u32]),
}

/// # Errors
///
/// Returns `converted_by_git` when only the user's git can convert the file,
/// `only_whole` for a submodule, for a file that became another type of file and for part
/// of a link's change, `stale_hunk` when the file's unstaged diff no longer holds the hunk
/// the view showed or another git staged the file meanwhile, `file_conflicted` when the
/// file is in conflict by then, `index_conflict` when the result would drop another path
/// from the index, and the git error when the diff will not read or the index will not
/// write.
pub fn stage_lines(
    repo: &Repository,
    file_path: &[u8],
    is_shown: impl Fn(&Hunk) -> bool,
    selection: LineSelection<'_>,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    write_gate::hold(repo, |repo| {
        user_converted::refuse_lines(repo, file_path)?;
        let patch = unstaged_patch(repo, file_path, options)?;
        if let Some(selected) = selected_lines(file_path, &patch, is_shown, selection)? {
            let (staged, towards) = (patch.delta().old_file(), patch.delta().new_file());
            let text = selected.applied_to(&text_of(repo, &staged)?);
            let edit = IndexEdit {
                file_path,
                staged,
                towards,
                text,
            };
            edit.write(repo)?;
        }

        LineActionOutcome::unstaged(repo, file_path)
    })
}

/// # Errors
///
/// As `stage_lines`, against the file's staged diff.
pub fn unstage_lines(
    repo: &Repository,
    file_path: &[u8],
    is_shown: impl Fn(&Hunk) -> bool,
    selection: LineSelection<'_>,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    write_gate::hold(repo, |repo| {
        let patch = staged_patch(repo, file_path, options)?;
        if let Some(selected) = selected_lines(file_path, &patch, is_shown, selection)? {
            let (staged, towards) = (patch.delta().new_file(), patch.delta().old_file());
            let text = selected.reverted_in(&text_of(repo, &staged)?);
            let edit = IndexEdit {
                file_path,
                staged,
                towards,
                text,
            };
            edit.write(repo)?;
        }

        LineActionOutcome::staged(repo, file_path)
    })
}

/// # Errors
///
/// As `stage_lines`, with `line_apply_failed` in place of `index_conflict` when the
/// working tree will not take the result.
pub fn discard_lines(
    repo: &Repository,
    file_path: &[u8],
    is_shown: impl Fn(&Hunk) -> bool,
    selection: LineSelection<'_>,
    options: &DiffRequestOptions,
) -> Result<LineActionOutcome, TrunkError> {
    write_gate::hold(repo, |repo| {
        user_converted::refuse_lines(repo, file_path)?;
        discard_from_working_tree(repo, file_path, is_shown, selection, options)?;

        LineActionOutcome::unstaged(repo, file_path)
    })
}

fn discard_from_working_tree(
    repo: &Repository,
    file_path: &[u8],
    is_shown: impl Fn(&Hunk) -> bool,
    selection: LineSelection<'_>,
    options: &DiffRequestOptions,
) -> Result<(), TrunkError> {
    // A tracked deletion has no file here. The patch tells whether
    // the original must exist or its path must still be vacant.
    let root = discard::working_tree(repo)
        .map_err(|error| TrunkError::new(Code::LineApplyFailed, error.to_string()))?;
    let original = discard::Entry::before_diff(repo, file_path);
    let patch = unstaged_patch(repo, file_path, options)?;
    let Some(selected) = selected_lines(file_path, &patch, is_shown, selection)? else {
        return Ok(());
    };

    if !patch.delta().old_file().exists() && selected.are_the_whole_hunk() {
        return original?.discard(repo, patch);
    }

    discard::revert_lines(
        repo,
        &root,
        git_path(file_path)?,
        original,
        patch,
        &selected,
    )
}

fn unstaged_patch<'r>(
    repo: &'r Repository,
    file_path: &[u8],
    options: &DiffRequestOptions,
) -> Result<Patch<'r>, TrunkError> {
    patch_of_lines(&unstaged_view_diff(repo, file_path, options)?, file_path)
}

fn staged_patch<'r>(
    repo: &'r Repository,
    file_path: &[u8],
    options: &DiffRequestOptions,
) -> Result<Patch<'r>, TrunkError> {
    patch_of_lines(&staged_diff(repo, options)?, file_path)
}

/// The file's change, refused where one side is a submodule or the two are files of
/// different types, since neither is made of lines.
fn patch_of_lines<'r>(diff: &Diff<'r>, file_path: &[u8]) -> Result<Patch<'r>, TrunkError> {
    let patch = match file_indices(diff, file_path).as_slice() {
        [] => Err(stale_hunk(file_path)),
        [index] => Patch::from_diff(diff, *index)?.ok_or_else(|| stale_hunk(file_path)),
        _ => Err(only_whole(
            file_path,
            "became another type of file, such as a link",
        )),
    }?;
    if a_side_is(file_mode::is_submodule, &patch) {
        return Err(only_whole(file_path, "is a submodule"));
    }

    Ok(patch)
}

fn selected_lines(
    file_path: &[u8],
    patch: &Patch<'_>,
    is_shown: impl Fn(&Hunk) -> bool,
    selection: LineSelection<'_>,
) -> Result<Option<SelectedLines>, TrunkError> {
    let hunk = hunks_of(patch)?
        .into_iter()
        .find(is_shown)
        .ok_or_else(|| stale_hunk(file_path))?;
    let Some(selected) = SelectedLines::of(hunk, selection) else {
        return Ok(None);
    };

    // A link's text is the place it points to, so part of the change is no place.
    if a_side_is(file_mode::is_link, patch) && !selected.are_the_whole_hunk() {
        return Err(only_whole(file_path, "is a link"));
    }

    Ok(Some(selected))
}

fn a_side_is(kind: impl Fn(u32) -> bool, patch: &Patch<'_>) -> bool {
    let delta = patch.delta();

    kind(delta.old_file().mode().into()) || kind(delta.new_file().mode().into())
}

fn only_whole(file_path: &[u8], why: &str) -> TrunkError {
    TrunkError::new(
        Code::OnlyWhole,
        format!(
            "{} {why}, so its change cannot be taken in parts.",
            display_git_path(file_path).text
        ),
    )
}

/// The text git holds for a side, and none for a side with no file.
fn text_of(repo: &Repository, side: &DiffFile<'_>) -> Result<Vec<u8>, TrunkError> {
    if !side.exists() {
        return Ok(Vec::new());
    }

    Ok(repo.find_blob(side.id())?.content().to_vec())
}

pub(super) fn stale_hunk(file_path: &[u8]) -> TrunkError {
    TrunkError::new(
        Code::StaleHunk,
        format!(
            "{} changed since its diff was shown",
            display_git_path(file_path).text
        ),
    )
}

#[cfg(test)]
mod tests;
