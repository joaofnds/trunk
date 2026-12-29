use crate::changed_run::ChangedRun;

pub(super) fn adding(diff: &[ChangedRun], line: u32) -> Option<usize> {
    diff.iter().position(|run| run.new_lines.contains(&line))
}

pub(super) fn touching(diff: &[ChangedRun], position: u32) -> Option<usize> {
    diff.iter()
        .position(|run| (run.new_lines.start - 1..run.new_lines.end).contains(&position))
}

pub(super) fn old_of(diff: &[ChangedRun], new: u32) -> u32 {
    let before = diff.iter().filter(|run| run.new_lines.end <= new);
    let (removed, added) = before.fold((0, 0), |(removed, added), run| {
        (
            removed + run.old_lines.end - run.old_lines.start,
            added + run.new_lines.end - run.new_lines.start,
        )
    });

    new - added + removed
}
