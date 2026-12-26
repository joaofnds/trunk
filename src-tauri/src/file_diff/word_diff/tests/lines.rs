use trunk_git::diff::Origin;

use crate::file_diff::DiffLine;
use crate::word_spans::LinePairing;

pub(super) fn del(content: &str) -> DiffLine {
    DiffLine {
        origin: Origin::Delete,
        content: content.to_string(),
        old_lineno: Some(1),
        new_lineno: None,
        spans: vec![],
        pairing: LinePairing::Unknown,
    }
}

pub(super) fn add(content: &str) -> DiffLine {
    DiffLine {
        origin: Origin::Add,
        content: content.to_string(),
        old_lineno: None,
        new_lineno: Some(1),
        spans: vec![],
        pairing: LinePairing::Unknown,
    }
}

/// git's "\\ No newline at end of file" marker, which libgit2 hands back as a
/// line of the hunk between the delete and the add it annotates.
pub(super) fn eofnl() -> DiffLine {
    DiffLine {
        origin: Origin::NoNewline,
        content: "\n\\ No newline at end of file\n".to_string(),
        old_lineno: None,
        new_lineno: None,
        spans: vec![],
        pairing: LinePairing::Unknown,
    }
}
