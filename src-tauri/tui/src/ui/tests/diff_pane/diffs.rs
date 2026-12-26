use trunk_git::diff::Origin;

use crate::diff::FileDiff;
use crate::fixture::{diff_line, hunk};

pub(super) fn context_diff(lines: &[&str]) -> FileDiff {
    FileDiff {
        binary: false,
        hunks: vec![hunk(
            "@@ -1 +1 @@",
            1,
            (1..)
                .zip(lines)
                .map(|(number, content)| {
                    diff_line(Origin::Context, content, Some(number), Some(number))
                })
                .collect(),
        )],
    }
}
