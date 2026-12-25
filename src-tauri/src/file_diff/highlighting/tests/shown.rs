use crate::file_diff::highlighting::enrich_file_diff;
use crate::file_diff::side_content::SideContent;
use crate::file_diff::{DiffHunk, DiffLine, DiffOrigin, FileDiff};
use crate::word_spans::LinePairing;
use trunk_git::status::Change;

pub(super) fn deleted(lineno: u32, content: &str) -> DiffLine {
    line(DiffOrigin::Delete, (Some(lineno), None), content)
}

pub(super) fn added(lineno: u32, content: &str) -> DiffLine {
    line(DiffOrigin::Add, (None, Some(lineno)), content)
}

pub(super) fn context(lineno: u32, content: &str) -> DiffLine {
    line(DiffOrigin::Context, (Some(lineno), Some(lineno)), content)
}

fn line(
    origin: DiffOrigin,
    (old_lineno, new_lineno): (Option<u32>, Option<u32>),
    content: &str,
) -> DiffLine {
    DiffLine {
        origin,
        content: format!("{content}\n"),
        old_lineno,
        new_lineno,
        spans: vec![],
        pairing: LinePairing::Unknown,
    }
}

/// The lines a view shows of `path`, whose sides read as `side` says, one hunk after
/// another.
pub(super) fn highlighted<const HUNKS: usize>(
    path: &str,
    hunks: [Vec<DiffLine>; HUNKS],
    side: SideContent,
) -> Vec<DiffLine> {
    let mut file = FileDiff {
        path: path.to_owned(),
        path_bytes: None,
        old_path: None,
        old_path_bytes: None,
        status: Some(Change::Modified),
        untracked: false,
        is_binary: false,
        old_size: None,
        new_size: None,
        old_id: None,
        new_id: None,
        hunks: hunks.into_iter().map(hunk).collect(),
    };
    enrich_file_diff(&mut file, &side);

    file.hunks.into_iter().flat_map(|hunk| hunk.lines).collect()
}

fn hunk(lines: Vec<DiffLine>) -> DiffHunk {
    let first = |numbers: fn(&DiffLine) -> Option<u32>| lines.iter().find_map(numbers);
    let count = |numbers: fn(&DiffLine) -> Option<u32>| {
        u32::try_from(lines.iter().filter_map(numbers).count()).unwrap()
    };
    DiffHunk {
        header: String::new(),
        old_start: first(|line| line.old_lineno).unwrap_or_default(),
        old_lines: count(|line| line.old_lineno),
        new_start: first(|line| line.new_lineno).unwrap_or_default(),
        new_lines: count(|line| line.new_lineno),
        fingerprint: None,
        lines,
    }
}

pub(crate) fn both_sides(old: &str, new: &str) -> SideContent {
    SideContent {
        old: Some(old.as_bytes().to_vec()),
        new: Some(new.as_bytes().to_vec()),
    }
}

pub(super) fn new_side(text: &str) -> SideContent {
    SideContent {
        old: None,
        new: Some(text.as_bytes().to_vec()),
    }
}

pub(crate) fn syntax_classes(line: &DiffLine) -> Vec<&str> {
    line.spans
        .iter()
        .map(|span| span.syntax_class.as_str())
        .filter(|class| !class.is_empty())
        .collect()
}
