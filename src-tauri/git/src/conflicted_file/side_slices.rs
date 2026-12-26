use std::ops::Range;

use git2::DiffOptions;

use super::pieces::{Piece, Side};
use crate::changed_run::ChangedRun;

/// Which of `side_lines` sit beside each piece. Each merged piece takes the side's own
/// lines there, found by diffing the side against the file with every conflict
/// resolved to it, and lines a merge removed at a conflict's edge go to the merged
/// piece beside it rather than into the conflict.
pub(super) fn side_slices(
    side_lines: &[&str],
    pieces: &[Piece<'_>],
    side: Side,
) -> Result<Vec<Range<usize>>, git2::Error> {
    let resolved: Vec<&str> = pieces
        .iter()
        .flat_map(|piece| piece.resolved_to(side))
        .copied()
        .collect();
    let runs = changed_runs(Compared {
        side: side_lines,
        resolved: &resolved,
    })?;

    let mut slices = Vec::with_capacity(pieces.len());
    let mut resolved_start = 0;
    let mut side_start = 0;
    for piece in pieces {
        let resolved_end = resolved_start + piece.resolved_to(side).len();
        let (early, late) = side_position(&runs, resolved_end);
        // A side that dropped a conflict's lines holds none of them, so an empty
        // conflict can end before the merged piece in front of it did.
        let side_end = match piece {
            Piece::Merged(_) => late,
            Piece::Conflict(_) => early.max(side_start),
        };

        slices.push(side_start..side_end);
        side_start = side_end;
        resolved_start = resolved_end;
    }

    Ok(slices)
}

struct Compared<'a> {
    side: &'a [&'a str],
    resolved: &'a [&'a str],
}

struct SideRun {
    side: Range<usize>,
    resolved: Range<usize>,
}

fn changed_runs(compared: Compared<'_>) -> Result<Vec<SideRun>, git2::Error> {
    let side = each_ending_in_a_newline(compared.side);
    let resolved = each_ending_in_a_newline(compared.resolved);
    let runs = ChangedRun::between(&side, &resolved, DiffOptions::new())?;

    Ok(runs
        .into_iter()
        .map(|run| SideRun {
            side: indexes(&run.old_lines),
            resolved: indexes(&run.new_lines),
        })
        .collect())
}

/// `lines` as text that libgit2 splits into exactly these lines. The carriage return of
/// a line ending stays out, since a side's last line can lack the one the file has.
fn each_ending_in_a_newline(lines: &[&str]) -> Vec<u8> {
    let mut text = Vec::with_capacity(lines.iter().map(|line| line.len() + 1).sum());
    for line in lines {
        text.extend_from_slice(line.strip_suffix('\r').unwrap_or(line).as_bytes());
        text.push(b'\n');
    }

    text
}

const fn indexes(lines: &Range<u32>) -> Range<usize> {
    lines.start as usize - 1..lines.end as usize - 1
}

/// Where the boundary before resolved line `at` falls in the side. Lines the side has
/// and the resolved file lacks at that boundary can go before it or after it, so both
/// ends come back, earliest first.
fn side_position(runs: &[SideRun], at: usize) -> (usize, usize) {
    let mut offset_side = 0;
    let mut offset_resolved = 0;
    for run in runs {
        if at < run.resolved.start || (at == run.resolved.start && !run.resolved.is_empty()) {
            let position = run.side.start - (run.resolved.start - at);
            return (position, position);
        }

        if at < run.resolved.end {
            let position = run.side.start + (at - run.resolved.start).min(run.side.len());
            return (position, position);
        }

        if at == run.resolved.end {
            let early = run.side.start + run.resolved.len().min(run.side.len());
            return (early, run.side.end);
        }

        offset_side = run.side.end;
        offset_resolved = run.resolved.end;
    }

    let position = offset_side + (at - offset_resolved);
    (position, position)
}
