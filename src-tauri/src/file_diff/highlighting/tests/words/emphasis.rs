use trunk_git::widen;

use crate::file_diff::DiffLine;
use crate::file_diff::highlighting::tests::shown::{added, both_sides, deleted, highlighted};

pub(super) fn edited(path: &str, old: &str, new: &str) -> Vec<DiffLine> {
    highlighted(
        path,
        [vec![deleted(1, old), added(1, new)]],
        both_sides(old, new),
    )
}

pub(super) fn utf16_slice(content: &str, start: u32, end: u32) -> String {
    let units: Vec<u16> = content.encode_utf16().collect();
    String::from_utf16_lossy(&units[widen::indexes(start..end)])
}

pub(super) fn emphasized(line: &DiffLine) -> Vec<String> {
    line.spans
        .iter()
        .filter(|span| span.emphasized)
        .map(|span| utf16_slice(&line.content, span.start, span.end))
        .collect()
}
