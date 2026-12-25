use git2::{Patch, Repository};

use crate::diff::{
    DiffRequestOptions, Hunk, Origin, file_indices, hunks_of, staged_diff, unstaged_view_diff,
};
use crate::error::{Code, TrunkError};
use crate::staging::{LineSelection, discard_lines, stage_lines, unstage_lines};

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

pub(super) fn unstaged_hunk(repo: &Repository, path: &str, position: usize) -> Hunk {
    unstaged_hunk_shown_with(&DiffRequestOptions::default(), repo, path, position)
}

pub(super) fn unstaged_hunk_shown_with(
    options: &DiffRequestOptions,
    repo: &Repository,
    path: &str,
    position: usize,
) -> Hunk {
    let diff = unstaged_view_diff(repo, path, options).unwrap();
    let file_patch = Patch::from_diff(&diff, 0).unwrap().unwrap();

    hunks_of(&file_patch).unwrap().swap_remove(position)
}

pub(super) fn staged_hunk(repo: &Repository, path: &str, position: usize) -> Hunk {
    let diff = staged_diff(repo, &DiffRequestOptions::default()).unwrap();
    let index = file_indices(&diff, path.as_bytes())[0];
    let file_patch = Patch::from_diff(&diff, index).unwrap().unwrap();

    hunks_of(&file_patch).unwrap().swap_remove(position)
}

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
    stage_hunk_shown_with(&DiffRequestOptions::default(), repo, path, shown)
}

pub(super) fn stage_hunk_shown_with(
    options: &DiffRequestOptions,
    repo: &Repository,
    path: &str,
    shown: &Hunk,
) -> Result<(), Code> {
    code(stage_lines(
        repo,
        path.as_bytes(),
        |hunk| hunk.is_shown_as(shown),
        LineSelection::WholeHunk,
        options,
    ))
}

/// Runs `meanwhile` once the hunk is found, before the index is written.
pub(super) fn stage_hunk_while(
    meanwhile: impl Fn(),
    repo: &Repository,
    path: &str,
    shown: &Hunk,
) -> Result<(), Code> {
    code(stage_lines(
        repo,
        path.as_bytes(),
        |hunk| {
            meanwhile();
            hunk.is_shown_as(shown)
        },
        LineSelection::WholeHunk,
        &DiffRequestOptions::default(),
    ))
}

pub(super) fn unstage_hunk_while(
    meanwhile: impl Fn(),
    repo: &Repository,
    path: &str,
    shown: &Hunk,
) -> Result<(), Code> {
    code(unstage_lines(
        repo,
        path.as_bytes(),
        |hunk| {
            meanwhile();
            hunk.is_shown_as(shown)
        },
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

pub(super) fn two_alike_blocks(first: &str, second: &str) -> String {
    let block = |middle: &str| format!("same\nsame\nsame\n{middle}\nsame\nsame\nsame\n");

    [block(first), "apart\n".repeat(10), block(second)].concat()
}

pub(super) fn code<T>(result: Result<T, TrunkError>) -> Result<(), Code> {
    result.map(drop).map_err(|error| error.code)
}
