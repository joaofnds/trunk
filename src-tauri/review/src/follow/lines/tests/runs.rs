use std::ops::Range;

use trunk_git::changed_run::ChangedRun;

pub(super) const fn run(old_lines: Range<u32>, new_lines: Range<u32>) -> ChangedRun {
    ChangedRun {
        old_lines,
        new_lines,
    }
}
