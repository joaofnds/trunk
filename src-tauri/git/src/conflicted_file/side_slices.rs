use std::ops::Range;

use super::pieces::{Piece, Side};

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
    let hunks = line_hunks(Compared {
        side: side_lines,
        resolved: &resolved,
    })?;

    let mut slices = Vec::with_capacity(pieces.len());
    let mut resolved_start = 0;
    let mut side_start = 0;
    for piece in pieces {
        let resolved_end = resolved_start + piece.resolved_to(side).len();
        let (early, late) = side_position(&hunks, resolved_end);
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

/// A side's lines, and the file's with every conflict resolved to that side.
struct Compared<'a> {
    side: &'a [&'a str],
    resolved: &'a [&'a str],
}

/// One change between a side and the resolved file, as line ranges in each.
struct Hunk {
    side: Range<usize>,
    resolved: Range<usize>,
}

fn line_hunks(compared: Compared<'_>) -> Result<Vec<Hunk>, git2::Error> {
    let mut options = git2::DiffOptions::new();
    options.context_lines(0).interhunk_lines(0).force_text(true);
    let side = each_ending_in_a_newline(compared.side);
    let resolved = each_ending_in_a_newline(compared.resolved);
    let patch = git2::Patch::from_buffers(&side, None, &resolved, None, Some(&mut options))?;

    (0..patch.num_hunks())
        .map(|index| {
            let (hunk, _) = patch.hunk(index)?;
            Ok(Hunk {
                side: hunk_range(hunk.old_start(), hunk.old_lines()),
                resolved: hunk_range(hunk.new_start(), hunk.new_lines()),
            })
        })
        .collect()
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

/// A hunk header's 1-based start as a range of line indexes. An empty range's start
/// names the line it follows, which is the index it sits before.
const fn hunk_range(start: u32, lines: u32) -> Range<usize> {
    let start = start as usize;
    let lines = lines as usize;
    if lines == 0 {
        start..start
    } else {
        start - 1..start - 1 + lines
    }
}

/// Where the boundary before resolved line `at` falls in the side. Lines the side has
/// and the resolved file lacks at that boundary can go before it or after it, so both
/// ends come back, earliest first.
fn side_position(hunks: &[Hunk], at: usize) -> (usize, usize) {
    let mut offset_side = 0;
    let mut offset_resolved = 0;
    for hunk in hunks {
        if at < hunk.resolved.start || (at == hunk.resolved.start && !hunk.resolved.is_empty()) {
            let position = hunk.side.start - (hunk.resolved.start - at);
            return (position, position);
        }

        if at < hunk.resolved.end {
            let position = hunk.side.start + (at - hunk.resolved.start).min(hunk.side.len());
            return (position, position);
        }

        if at == hunk.resolved.end {
            let early = hunk.side.start + hunk.resolved.len().min(hunk.side.len());
            return (early, hunk.side.end);
        }

        offset_side = hunk.side.end;
        offset_resolved = hunk.resolved.end;
    }

    let position = offset_side + (at - offset_resolved);
    (position, position)
}
