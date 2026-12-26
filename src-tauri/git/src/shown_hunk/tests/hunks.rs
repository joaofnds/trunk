use std::sync::Arc;

use crate::diff::{Hunk, Line, Origin, PatchFile};

pub(super) fn line(origin: Origin, content: &str) -> Line {
    Line {
        origin,
        content: content.as_bytes().to_vec(),
        old_lineno: None,
        new_lineno: None,
    }
}

pub(super) fn hunk(old_start: u32, lines: Vec<Line>) -> Hunk {
    Hunk {
        old_file: None,
        new_file: None,
        header: Vec::new(),
        old_start,
        old_lines: 0,
        new_start: 0,
        new_lines: 0,
        lines,
    }
}

pub(super) fn rewrite_at(old_start: u32) -> Hunk {
    hunk(
        old_start,
        vec![
            line(Origin::Context, "before\n"),
            line(Origin::Delete, "old\n"),
            line(Origin::Add, "new\n"),
        ],
    )
}

pub(super) fn rewrite_of(path: &str, mode: u32) -> Hunk {
    Hunk {
        new_file: Some(Arc::new(PatchFile {
            path: path.into(),
            mode,
        })),
        ..rewrite_at(20)
    }
}
