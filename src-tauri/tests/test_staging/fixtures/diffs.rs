use trunk_git::diff::DiffRequestOptions;
use trunk_lib::file_diff::DiffOrigin;

pub fn ignore_whitespace() -> DiffRequestOptions {
    DiffRequestOptions {
        ignore_whitespace: true,
        ..DiffRequestOptions::default()
    }
}

/// The indices of a hunk's changed lines, additions and deletions both.
pub fn changed_lines(ctx_diff: &[trunk_lib::file_diff::FileDiff], hunk: usize) -> Vec<u32> {
    ctx_diff[0].hunks[hunk]
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.origin, DiffOrigin::Add | DiffOrigin::Delete))
        .map(|(i, _)| u32::try_from(i).unwrap())
        .collect()
}
