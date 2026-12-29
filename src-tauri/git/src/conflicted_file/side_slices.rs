use std::ops::Range;

use super::line_runs::{Compared, LineRun, changed_runs};
use super::pieces::{Piece, Side};

/// Lines a merge removed at a conflict's edge go to the merged piece beside it rather
/// than into the conflict.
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
        old: side_lines,
        new: &resolved,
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

/// Lines the side has and the resolved file lacks at that boundary can go before it or
/// after it, so both ends come back, earliest first.
fn side_position(runs: &[LineRun], at: usize) -> (usize, usize) {
    let mut offset_side = 0;
    let mut offset_resolved = 0;
    for run in runs {
        if at < run.new.start || (at == run.new.start && !run.new.is_empty()) {
            let position = run.old.start - (run.new.start - at);
            return (position, position);
        }

        if at < run.new.end {
            let position = run.old.start + (at - run.new.start).min(run.old.len());
            return (position, position);
        }

        if at == run.new.end {
            let early = run.old.start + run.new.len().min(run.old.len());
            return (early, run.old.end);
        }

        offset_side = run.old.end;
        offset_resolved = run.new.end;
    }

    let position = offset_side + (at - offset_resolved);

    (position, position)
}
