use git2::{Patch, Repository};

use crate::diff::{
    DiffRequestOptions, Hunk, Origin, file_index, hunks_of, staged_diff, unstaged_view_diff,
};
use crate::error::{Code, TrunkError};
use crate::staging::{LineSelection, discard_lines, stage_lines, unstage_lines};

/// Thirty numbered lines, each one in `rewritten` reading "rewritten" after its
/// number.
pub(super) fn numbered(rewritten: &[u32]) -> String {
    (1..=30)
        .map(|number| {
            if rewritten.contains(&number) {
                format!("line {number} rewritten\n")
            } else {
                format!("line {number}\n")
            }
        })
        .collect()
}

/// The hunk at `position` of the file's unstaged diff, as a view shows it.
pub(super) fn unstaged_hunk(repo: &Repository, path: &str, position: usize) -> Hunk {
    let diff = unstaged_view_diff(repo, path, &DiffRequestOptions::default()).unwrap();
    let file_patch = Patch::from_diff(&diff, 0).unwrap().unwrap();

    hunks_of(&file_patch).unwrap().swap_remove(position)
}

/// The hunk at `position` of the file's staged diff, as a view shows it.
pub(super) fn staged_hunk(repo: &Repository, path: &str, position: usize) -> Hunk {
    let diff = staged_diff(repo, &DiffRequestOptions::default()).unwrap();
    let index = file_index(&diff, path.as_bytes()).unwrap();
    let file_patch = Patch::from_diff(&diff, index).unwrap().unwrap();

    hunks_of(&file_patch).unwrap().swap_remove(position)
}

/// The index in `hunk` of its line of `origin` holding `content`.
pub(super) fn line_of(hunk: &Hunk, origin: Origin, content: &str) -> u32 {
    let position = hunk
        .lines
        .iter()
        .position(|line| line.origin == origin && line.content == content.as_bytes())
        .unwrap();

    u32::try_from(position).unwrap()
}

pub(super) fn stage_shown_lines(repo: &Repository, shown: &Hunk, lines: &[u32]) {
    stage_lines(
        repo,
        b"a",
        |hunk| hunk.is_shown_as(shown),
        LineSelection::Lines(lines),
        &DiffRequestOptions::default(),
    )
    .unwrap();
}

pub(super) fn stage_hunk(repo: &Repository, path: &str, shown: &Hunk) -> Result<(), Code> {
    code(stage_lines(
        repo,
        path.as_bytes(),
        |hunk| hunk.is_shown_as(shown),
        LineSelection::WholeHunk,
        &DiffRequestOptions::default(),
    ))
}

pub(super) fn unstage_hunk(repo: &Repository, path: &str, shown: &Hunk) -> Result<(), Code> {
    code(unstage_lines(
        repo,
        path.as_bytes(),
        |hunk| hunk.is_shown_as(shown),
        LineSelection::WholeHunk,
        &DiffRequestOptions::default(),
    ))
}

pub(super) fn discard_hunk(repo: &Repository, path: &str, shown: &Hunk) -> Result<(), Code> {
    code(discard_lines(
        repo,
        path.as_bytes(),
        |hunk| hunk.is_shown_as(shown),
        LineSelection::WholeHunk,
        &DiffRequestOptions::default(),
    ))
}

/// A file of two blocks ten lines apart, each its middle line, `first` or
/// `second`, between three lines of "same" on either side, so a change to both is
/// two hunks of the same lines.
pub(super) fn two_alike_blocks(first: &str, second: &str) -> String {
    let block = |middle: &str| format!("same\nsame\nsame\n{middle}\nsame\nsame\nsame\n");

    [block(first), "apart\n".repeat(10), block(second)].concat()
}

pub(super) fn code<T>(result: Result<T, TrunkError>) -> Result<(), Code> {
    result.map(drop).map_err(|error| error.code)
}
