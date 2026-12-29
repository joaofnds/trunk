use std::path::Path;

use crate::line_origin::{LineOrigin, LineOrigins, UncommittedChange};

pub(super) fn added_lines(diff: &git2::Diff<'_>, path: &str) -> Vec<u32> {
    let Some(delta) = diff
        .deltas()
        .position(|delta| delta.new_file().path() == Some(Path::new(path)))
    else {
        return Vec::new();
    };

    let Some(drawn) = git2::Patch::from_diff(diff, delta).unwrap() else {
        return Vec::new();
    };

    let mut added = Vec::new();
    for hunk in 0..drawn.num_hunks() {
        for line in 0..drawn.num_lines_in_hunk(hunk).unwrap() {
            let line = drawn.line_in_hunk(hunk, line).unwrap();
            if line.origin() == '+' {
                added.push(line.new_lineno().unwrap());
            }
        }
    }

    added
}

pub(super) fn written_lines(found: &LineOrigins, change: UncommittedChange) -> Vec<u32> {
    (1..)
        .zip(found.iter())
        .filter(|(_, origin)| *origin == LineOrigin::Written(change))
        .map(|(line, _)| line)
        .collect()
}
