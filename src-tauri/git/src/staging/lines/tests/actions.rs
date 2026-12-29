//! A line is named as a patch writes it, its sign first.

use git2::Repository;

use crate::diff::{DiffRequestOptions, Hunk, Line, Origin};
use crate::error::Code;
use crate::git_path::GitPath;
use crate::shown_hunk::ShownHunk;
use crate::staging::{LineActionOutcome, LineSelection, discard_lines, stage_lines, unstage_lines};

type Outcome = Result<LineActionOutcome, Code>;

pub(super) fn stage_hunk(repo: &Repository, path: impl Into<GitPath>, shown: &Hunk) -> Outcome {
    stage_hunk_shown_with(&DiffRequestOptions::default(), repo, path, shown)
}

pub(super) fn stage_hunk_shown_with(
    options: &DiffRequestOptions,
    repo: &Repository,
    path: impl Into<GitPath>,
    shown: &Hunk,
) -> Outcome {
    stage_lines(
        repo,
        &path.into(),
        |hunk| ShownHunk::of(shown).matches(hunk),
        LineSelection::WholeHunk,
        options,
    )
    .map_err(|error| error.code)
}

/// Runs `meanwhile` once the hunk is found, before the index is written.
pub(super) fn stage_hunk_while(
    meanwhile: impl Fn(),
    repo: &Repository,
    path: impl Into<GitPath>,
    shown: &Hunk,
) -> Outcome {
    stage_lines(
        repo,
        &path.into(),
        |hunk| {
            meanwhile();
            ShownHunk::of(shown).matches(hunk)
        },
        LineSelection::WholeHunk,
        &DiffRequestOptions::default(),
    )
    .map_err(|error| error.code)
}

pub(super) fn stage_these_lines(
    repo: &Repository,
    path: impl Into<GitPath>,
    shown: &Hunk,
    lines: &[&str],
) -> Outcome {
    stage_lines(
        repo,
        &path.into(),
        |hunk| ShownHunk::of(shown).matches(hunk),
        LineSelection::Lines(&positions_of(lines, shown)),
        &DiffRequestOptions::default(),
    )
    .map_err(|error| error.code)
}

pub(super) fn unstage_hunk(repo: &Repository, path: impl Into<GitPath>, shown: &Hunk) -> Outcome {
    unstage_hunk_shown_with(&DiffRequestOptions::default(), repo, path, shown)
}

pub(super) fn unstage_hunk_shown_with(
    options: &DiffRequestOptions,
    repo: &Repository,
    path: impl Into<GitPath>,
    shown: &Hunk,
) -> Outcome {
    unstage_lines(
        repo,
        &path.into(),
        |hunk| ShownHunk::of(shown).matches(hunk),
        LineSelection::WholeHunk,
        options,
    )
    .map_err(|error| error.code)
}

pub(super) fn unstage_hunk_while(
    meanwhile: impl Fn(),
    repo: &Repository,
    path: impl Into<GitPath>,
    shown: &Hunk,
) -> Outcome {
    unstage_lines(
        repo,
        &path.into(),
        |hunk| {
            meanwhile();
            ShownHunk::of(shown).matches(hunk)
        },
        LineSelection::WholeHunk,
        &DiffRequestOptions::default(),
    )
    .map_err(|error| error.code)
}

pub(super) fn unstage_these_lines(
    repo: &Repository,
    path: impl Into<GitPath>,
    shown: &Hunk,
    lines: &[&str],
) -> Outcome {
    unstage_lines(
        repo,
        &path.into(),
        |hunk| ShownHunk::of(shown).matches(hunk),
        LineSelection::Lines(&positions_of(lines, shown)),
        &DiffRequestOptions::default(),
    )
    .map_err(|error| error.code)
}

pub(super) fn discard_hunk(repo: &Repository, path: impl Into<GitPath>, shown: &Hunk) -> Outcome {
    discard_hunk_shown_with(&DiffRequestOptions::default(), repo, path, shown)
}

pub(super) fn discard_hunk_shown_with(
    options: &DiffRequestOptions,
    repo: &Repository,
    path: impl Into<GitPath>,
    shown: &Hunk,
) -> Outcome {
    discard_lines(
        repo,
        &path.into(),
        |hunk| ShownHunk::of(shown).matches(hunk),
        LineSelection::WholeHunk,
        options,
    )
    .map_err(|error| error.code)
}

pub(super) fn discard_these_lines(
    repo: &Repository,
    path: impl Into<GitPath>,
    shown: &Hunk,
    lines: &[&str],
) -> Outcome {
    discard_lines(
        repo,
        &path.into(),
        |hunk| ShownHunk::of(shown).matches(hunk),
        LineSelection::Lines(&positions_of(lines, shown)),
        &DiffRequestOptions::default(),
    )
    .map_err(|error| error.code)
}

fn positions_of(lines: &[&str], hunk: &Hunk) -> Vec<u32> {
    let shown: Vec<_> = hunk.lines.iter().map(as_in_a_patch).collect();

    lines
        .iter()
        .map(|line| (0..).zip(&shown).find(|(_, shown)| shown == line))
        .map(|found| found.expect("the hunk holds the line").0)
        .collect()
}

fn as_in_a_patch(line: &Line) -> String {
    let sign = match line.origin {
        Origin::Add => '+',
        Origin::Delete => '-',
        Origin::Context => ' ',
        Origin::NoNewline => '\\',
    };

    format!("{sign}{}", String::from_utf8_lossy(&line.content))
}
