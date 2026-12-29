use std::ops::Range;

use git2::DiffOptions;

use crate::changed_run::ChangedRun;
use crate::widen;

/// Lines count from 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineRun {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

pub(super) struct Compared<'a, L> {
    pub old: &'a [L],
    pub new: &'a [L],
}

pub(super) fn changed_runs<L: AsRef<str>>(
    compared: Compared<'_, L>,
) -> Result<Vec<LineRun>, git2::Error> {
    let old = each_ending_in_a_newline(compared.old);
    let new = each_ending_in_a_newline(compared.new);
    let runs = ChangedRun::between(&old, &new, DiffOptions::new())?;

    Ok(runs
        .into_iter()
        .map(|run| LineRun {
            old: indexes(&run.old_lines),
            new: indexes(&run.new_lines),
        })
        .collect())
}

/// The carriage return of a line ending stays out, since a side's last line can lack the
/// one the file has.
fn each_ending_in_a_newline<L: AsRef<str>>(lines: &[L]) -> Vec<u8> {
    let mut text = Vec::with_capacity(lines.iter().map(|line| line.as_ref().len() + 1).sum());
    for line in lines {
        let line = line.as_ref();
        text.extend_from_slice(line.strip_suffix('\r').unwrap_or(line).as_bytes());
        text.push(b'\n');
    }

    text
}

fn indexes(lines: &Range<u32>) -> Range<usize> {
    widen::index(lines.start) - 1..widen::index(lines.end) - 1
}
