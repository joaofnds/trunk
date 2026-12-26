use trunk_git::diff::Origin;
use trunk_lib::file_diff::{DiffLine, FileDiff};

/// The lines a diff draws, each behind the sign a patch gives it.
pub(crate) fn drawn(diff: &FileDiff) -> String {
    lines(diff).map(signed).collect()
}

/// The lines a diff adds and removes, each behind its sign.
pub(crate) fn drawn_changes(diff: &FileDiff) -> String {
    lines(diff)
        .filter(|line| matches!(line.origin, Origin::Add | Origin::Delete))
        .map(signed)
        .collect()
}

fn lines(diff: &FileDiff) -> impl Iterator<Item = &DiffLine> {
    diff.hunks.iter().flat_map(|hunk| &hunk.lines)
}

fn signed(line: &DiffLine) -> String {
    format!("{}{}", sign(line.origin), line.content)
}

const fn sign(origin: Origin) -> char {
    match origin {
        Origin::Context => ' ',
        Origin::Add => '+',
        Origin::Delete => '-',
        Origin::NoNewline => '\\',
    }
}
