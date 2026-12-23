//! The file git wrote, read into what stands between its conflicts and each conflict.

use super::markers::Markers;

/// The marker size git writes when no `conflict-marker-size` attribute sets one.
pub const DEFAULT_MARKER_SIZE: usize = 7;

/// Whether `working` still holds a conflict git wrote with markers of `marker_size`,
/// or of the default size, closed or not.
#[must_use]
pub fn holds_conflict(working: &str, marker_size: usize) -> bool {
    !matches!(read(working, marker_size), Reading::NoConflict)
}

/// The file between its conflicts, and each conflict. A merged piece stands before,
/// between and after the conflicts, empty where nothing does, so every conflict edge
/// has a merged piece beside it.
pub(super) enum Piece<'a> {
    Merged(Vec<&'a str>),
    Conflict(ConflictLines<'a>),
}

#[derive(Default)]
pub(super) struct ConflictLines<'a> {
    pub(super) base: Option<Vec<&'a str>>,
    pub(super) ours: Vec<&'a str>,
    pub(super) theirs: Vec<&'a str>,
}

#[derive(Clone, Copy)]
pub(super) enum Side {
    Ours,
    Theirs,
}

impl<'a> Piece<'a> {
    /// What the file holds here once every conflict is resolved to `side`.
    pub(super) fn resolved_to(&self, side: Side) -> &[&'a str] {
        match (self, side) {
            (Self::Merged(merged), _) => merged,
            (Self::Conflict(conflict), Side::Ours) => &conflict.ours,
            (Self::Conflict(conflict), Side::Theirs) => &conflict.theirs,
        }
    }

    /// What the sides both changed here, or None where git's markers leave it out.
    pub(super) fn base(&self) -> Option<&[&'a str]> {
        match self {
            Self::Merged(merged) => Some(merged),
            Self::Conflict(conflict) => conflict.base.as_deref(),
        }
    }
}

/// The file split as the editor joins it back: on every newline, so a file that ends in
/// one ends in an empty line.
pub(super) fn split_lines(text: &str) -> Vec<&str> {
    text.split('\n').collect()
}

pub(super) enum Reading<'a> {
    Conflicts(Vec<Piece<'a>>),
    NoConflict,
    Unclosed,
}

/// The file read at the size its attributes name, or at git's default when that finds
/// no conflict, since an attribute the merge itself brought in was not the one git
/// wrote the markers with.
pub(super) fn read(working: &str, marker_size: usize) -> Reading<'_> {
    match pieces(working, &Markers::new(marker_size)) {
        Reading::NoConflict if marker_size != DEFAULT_MARKER_SIZE => {
            pieces(working, &Markers::new(DEFAULT_MARKER_SIZE))
        }
        reading => reading,
    }
}

fn pieces<'a>(working: &'a str, markers: &Markers) -> Reading<'a> {
    let mut pieces = Vec::new();
    let mut merged: Vec<&str> = Vec::new();
    let mut open: Option<OpenConflict<'_>> = None;

    for line in split_lines(working) {
        match open.as_mut() {
            None if markers.opens(line) => open = Some(OpenConflict::new()),
            None => merged.push(line),
            Some(conflict) => {
                if conflict.take(line, markers) == Progress::Closed
                    && let Some(conflict) = open.take()
                {
                    pieces.push(Piece::Merged(std::mem::take(&mut merged)));
                    pieces.push(Piece::Conflict(conflict.lines));
                }
            }
        }
    }

    if open.is_some() {
        return Reading::Unclosed;
    }

    if pieces.is_empty() {
        return Reading::NoConflict;
    }

    pieces.push(Piece::Merged(merged));

    Reading::Conflicts(pieces)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Ours,
    Base,
    Theirs,
}

#[derive(PartialEq, Eq)]
enum Progress {
    Open,
    Closed,
}

/// A conflict whose closing marker has not been read yet.
struct OpenConflict<'a> {
    section: Section,
    lines: ConflictLines<'a>,
}

impl<'a> OpenConflict<'a> {
    fn new() -> Self {
        Self {
            section: Section::Ours,
            lines: ConflictLines::default(),
        }
    }

    fn take(&mut self, line: &'a str, markers: &Markers) -> Progress {
        match self.section {
            Section::Ours if markers.starts_base(line) => {
                self.section = Section::Base;
                self.lines.base = Some(Vec::new());
            }
            Section::Ours | Section::Base if markers.separates(line) => {
                self.section = Section::Theirs;
            }
            Section::Theirs if markers.closes(line) => return Progress::Closed,
            Section::Ours => self.lines.ours.push(line),
            Section::Base => self.lines.base.get_or_insert_default().push(line),
            Section::Theirs => self.lines.theirs.push(line),
        }

        Progress::Open
    }
}
