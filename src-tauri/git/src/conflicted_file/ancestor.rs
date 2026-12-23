use super::pieces::{Piece, Reading, read};

/// A conflict as the merge editor shows it: its place among the file's conflicts, and
/// both sides' lines.
#[derive(Debug, Clone, Copy)]
pub struct ShownConflict<'a> {
    pub ordinal: usize,
    pub ours: &'a [String],
    pub theirs: &'a [String],
}

/// What `ancestor`, the indexed file, holds where `shown` is, as `working`'s markers say.
///
/// None where the conflict in that place no longer has those sides, or where putting
/// every marked base in its conflict's place does not give back `ancestor`. Finding the
/// base's text somewhere in the file would not say which conflict it belongs to.
#[must_use]
pub fn marked_ancestor<'a>(
    working: &'a str,
    marker_size: usize,
    shown: ShownConflict<'_>,
    ancestor: &str,
) -> Option<Vec<&'a str>> {
    let Reading::Conflicts(pieces) = read(working, marker_size) else {
        return None;
    };

    let conflict = pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::Conflict(conflict) => Some(conflict),
            Piece::Merged(_) => None,
        })
        .nth(shown.ordinal)
        .filter(|conflict| conflict.ours == shown.ours && conflict.theirs == shown.theirs)?;

    let merged_from: Vec<&[&str]> = pieces.iter().map(Piece::base).collect::<Option<_>>()?;
    if !merged_from.concat().into_iter().eq(ancestor.split('\n')) {
        return None;
    }

    conflict.base.clone()
}

#[cfg(test)]
mod tests;
