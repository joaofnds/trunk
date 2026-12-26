use git2::{Patch, Repository};

use crate::diff::{
    DiffRequestOptions, Hunk, file_indices, hunks_of, staged_diff, unstaged_view_diff,
};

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

pub(super) fn two_alike_blocks(first: &str, second: &str) -> String {
    let block = |middle: &str| format!("same\nsame\nsame\n{middle}\nsame\nsame\nsame\n");

    [block(first), "apart\n".repeat(10), block(second)].concat()
}

pub(super) fn ignoring_whitespace() -> DiffRequestOptions {
    DiffRequestOptions {
        ignore_whitespace: true,
        ..DiffRequestOptions::default()
    }
}

pub(super) fn with_context(context_lines: u32) -> DiffRequestOptions {
    DiffRequestOptions {
        context_lines,
        ..DiffRequestOptions::default()
    }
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
    staged_hunk_shown_with(&DiffRequestOptions::default(), repo, path, position)
}

pub(super) fn staged_hunk_shown_with(
    options: &DiffRequestOptions,
    repo: &Repository,
    path: &str,
    position: usize,
) -> Hunk {
    let diff = staged_diff(repo, options).unwrap();
    let index = file_indices(&diff, path.as_bytes())[0];
    let file_patch = Patch::from_diff(&diff, index).unwrap().unwrap();

    hunks_of(&file_patch).unwrap().swap_remove(position)
}
