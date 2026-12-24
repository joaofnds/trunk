mod outcome;

pub use outcome::LineActionOutcome;

use git2::{ApplyLocation, Delta, Diff, DiffDelta, ErrorCode, Index, Patch, Repository};

use super::paths::index_path_conflict;
use super::{discard, user_converted};
use crate::diff::{
    DiffRequestOptions, Hunk, Origin, file_indices, hunks_of, staged_diff, unstaged_view_diff,
};
use crate::error::{Code, TrunkError};
use crate::git_path::{display_git_path, git_path};
use crate::patch::{Direction, partial_patch_text};
use crate::write_gate;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineSelection<'a> {
    WholeHunk,
    /// Zero-based indices in the hunk, counting context and no-newline markers.
    Lines(&'a [u32]),
}

/// Stages the selection in the hunk `is_shown` picks out of the file's unstaged diff.
///
/// # Errors
///
/// Returns `converted_by_git` when only the user's git can convert the file,
/// `type_changed` when the file became a link or a link became the file, `stale_hunk`
/// when the file's unstaged diff no longer holds the hunk the view showed,
/// `patch_parse_failed` when the rebuilt patch will not parse, `line_apply_failed` when it
/// will not apply, and the git error when the diff will not read.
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
        let selection = selected_patch(file_path, &patch, is_shown, selection, Direction::Apply)?;
        apply_to_index(repo, selection.as_ref())?;

        LineActionOutcome::unstaged(repo, file_path)
    })
}

/// Unstages the selection in the hunk `is_shown` picks out of the file's staged diff.
///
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
        let selection = selected_patch(file_path, &patch, is_shown, selection, Direction::Revert)?;
        apply_to_index(repo, selection.as_ref())?;

        LineActionOutcome::staged(repo, file_path)
    })
}

/// Discards the selection in the hunk `is_shown` picks out of the file's unstaged diff.
///
/// # Errors
///
/// As `stage_lines`.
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
    // A tracked deletion has no file here. The patch tells us whether
    // the original must exist or its path must still be vacant.
    let root = discard::working_tree(repo)
        .map_err(|error| TrunkError::new(Code::LineApplyFailed, error.to_string()))?;
    let original = discard::Entry::before_diff(repo, file_path);
    let patch = unstaged_patch(repo, file_path, options)?;
    let Some(change) = selected_patch(file_path, &patch, is_shown, selection, Direction::Revert)?
    else {
        return Ok(());
    };

    if change
        .deltas()
        .any(|delta| delta.status() == Delta::Deleted)
    {
        // libgit2 removes a deleted path without comparing the file it unlinks.
        return original?.discard(repo, patch);
    }

    discard::apply_selection(repo, &root, git_path(file_path)?, original, patch, &change)
}

/// The file's unstaged diff, index to working tree, as the view built it. A file with no
/// unstaged change, or a binary one, no longer holds the hunk the view showed.
fn unstaged_patch<'r>(
    repo: &'r Repository,
    file_path: &[u8],
    options: &DiffRequestOptions,
) -> Result<Patch<'r>, TrunkError> {
    patch_of_lines(&unstaged_view_diff(repo, file_path, options)?, file_path)
}

/// The file's staged diff, HEAD to index, as the view built it, found as the view finds
/// it.
fn staged_patch<'r>(
    repo: &'r Repository,
    file_path: &[u8],
    options: &DiffRequestOptions,
) -> Result<Patch<'r>, TrunkError> {
    patch_of_lines(&staged_diff(repo, options)?, file_path)
}

/// The file's change, refused where it is one of type, since a link's text is the place
/// it points to and no line of a file belongs in it.
fn patch_of_lines<'r>(diff: &Diff<'r>, file_path: &[u8]) -> Result<Patch<'r>, TrunkError> {
    match file_indices(diff, file_path).as_slice() {
        [] => Err(stale_hunk(file_path)),
        [index] => Patch::from_diff(diff, *index)?.ok_or_else(|| stale_hunk(file_path)),
        _ => Err(TrunkError::new(
            Code::TypeChanged,
            format!(
                "{} became another type of file, such as a link, so it can only be staged, unstaged or discarded whole.",
                display_git_path(file_path).0
            ),
        )),
    }
}

fn selected_patch(
    file_path: &[u8],
    patch: &Patch<'_>,
    is_shown: impl Fn(&Hunk) -> bool,
    selection: LineSelection<'_>,
    direction: Direction,
) -> Result<Option<Diff<'static>>, TrunkError> {
    let (hunk_index, hunk) = hunks_of(patch)?
        .into_iter()
        .enumerate()
        .find(|(_, hunk)| is_shown(hunk))
        .ok_or_else(|| stale_hunk(file_path))?;
    let lines = match selection {
        LineSelection::WholeHunk => &hunk.changed_lines(),
        LineSelection::Lines(indices) => indices,
    };
    let includes_change = lines
        .iter()
        .filter_map(|&index| hunk.lines.get(index as usize))
        .any(|line| matches!(line.origin, Origin::Add | Origin::Delete));
    if !includes_change {
        return Ok(None);
    }

    let text = partial_patch_text(file_path, patch, hunk_index, lines, direction)?;
    Diff::from_buffer(&text)
        .map(Some)
        .map_err(|error| TrunkError::new(Code::PatchParseFailed, error.message().to_owned()))
}

/// The refusal of an action on a hunk the file no longer holds.
pub(super) fn stale_hunk(file_path: &[u8]) -> TrunkError {
    TrunkError::new(
        Code::StaleHunk,
        format!(
            "{} changed since its diff was shown",
            display_git_path(file_path).0
        ),
    )
}

fn apply_to_index(repo: &Repository, selection: Option<&Diff<'_>>) -> Result<(), TrunkError> {
    let Some(patch) = selection else {
        return Ok(());
    };

    for delta in patch.deltas() {
        if matches!(delta.status(), Delta::Added | Delta::Renamed) {
            check_index_destination(&repo.index()?, &delta)?;
        }
    }

    apply(repo, patch, ApplyLocation::Index)
}

pub(super) fn apply(
    repo: &Repository,
    patch: &Diff<'_>,
    location: ApplyLocation,
) -> Result<(), TrunkError> {
    repo.apply(patch, location, None)
        .map_err(|e| TrunkError::new(Code::LineApplyFailed, e.message().to_owned()))
}

/// libgit2 replaces a conflicting parent or subtree when it adds an index
/// entry. Only the source of this rename is allowed to disappear.
fn check_index_destination(index: &Index, delta: &DiffDelta<'_>) -> Result<(), TrunkError> {
    let source = delta.old_file();
    let from = source.path().filter(|_| source.exists());
    let target = delta.new_file();
    let to = target.path().ok_or_else(index_path_conflict)?;

    for ancestor in to
        .ancestors()
        .take_while(|path| !path.as_os_str().is_empty())
    {
        if Some(ancestor) != from && index.get_path(ancestor, 0).is_some() {
            return Err(index_path_conflict());
        }
    }

    let mut prefix = to.as_os_str().as_encoded_bytes().to_vec();
    prefix.push(b'/');
    match index.find_prefix(prefix.as_slice()) {
        Ok(first) => {
            // At most one entry in this range can be the rename source.
            for position in first..=first + 1 {
                if let Some(entry) = index.get(position)
                    && entry.path.starts_with(&prefix)
                    && Some(git_path(&entry.path)?) != from
                {
                    return Err(index_path_conflict());
                }
            }
        }
        Err(error) if error.code() == ErrorCode::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    Ok(())
}

#[cfg(test)]
mod tests;
