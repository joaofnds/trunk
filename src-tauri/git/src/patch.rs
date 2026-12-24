//! The text of a patch that takes some lines of one hunk of a file's diff, as git writes
//! one, for libgit2 to apply to the index or the working tree.

mod header;
mod hunk;

use crate::error::TrunkError;
use header::PatchHeader;
use hunk::HunkBody;
use std::collections::HashSet;

/// Which way a patch takes the lines it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    /// From the hunk's old side to its new side.
    Apply,
    /// Back from the hunk's new side to its old side.
    Revert,
}

/// Build a partial unified diff patch from selected line indices.
///
/// Applying (staging) builds a forward patch from the source diff.
///   - Selected `+` lines: kept as `+` (staged)
///   - Selected `-` lines: kept as `-` (staged)
///   - Unselected `+` lines: skipped (not staged)
///   - Unselected `-` lines: converted to context (not staged)
///
/// Reverting (unstaging or discarding) builds a reverse patch from a forward diff.
///   - Selected `+` lines: become `-` (undo the add)
///   - Selected `-` lines: become `+` (undo the delete)
///   - Unselected `+` lines: become context (keep the add)
///   - Unselected `-` lines: skipped (absent from the side the patch starts from)
///   - `old_start/new_start` are swapped (old=new side of original, new=old side)
///
/// # Errors
///
/// Returns the git error when the hunk or one of its lines will not load.
pub(crate) fn partial_patch_text(
    file_path: &[u8],
    patch: &git2::Patch<'_>,
    hunk_idx: usize,
    selected_indices: &[u32],
    direction: Direction,
) -> Result<Vec<u8>, TrunkError> {
    let (hunk, _) = patch.hunk(hunk_idx)?;
    let old_start = match direction {
        Direction::Apply => hunk.old_start(),
        Direction::Revert => hunk.new_start(),
    };
    let selected: HashSet<u32> = selected_indices.iter().copied().collect();
    let body = HunkBody::rewrite(patch, hunk_idx, &selected, direction)?;
    let header = PatchHeader::of(&patch.delta(), file_path, direction, body.leaves_no_lines());

    Ok([header.text(), body.text(old_start)].concat())
}
