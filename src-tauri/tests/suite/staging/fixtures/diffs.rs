use trunk_git::diff::DiffRequestOptions;
use trunk_lib::file_diff::{DiffLine, DiffOrigin, FileDiff};

pub(crate) fn ignore_whitespace() -> DiffRequestOptions {
    DiffRequestOptions {
        ignore_whitespace: true,
        ..DiffRequestOptions::default()
    }
}

pub(crate) fn changed_lines(diff: &FileDiff, hunk: usize) -> Vec<u32> {
    diff.hunks[hunk]
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.origin, DiffOrigin::Add | DiffOrigin::Delete))
        .map(|(i, _)| u32::try_from(i).unwrap())
        .collect()
}

pub(crate) fn lines_reading(diff: &FileDiff, wanted: &[&str]) -> Vec<u32> {
    let lines: Vec<String> = diff.hunks[0].lines.iter().map(as_in_a_patch).collect();

    wanted
        .iter()
        .map(|text| lines.iter().position(|line| line == text))
        .map(|found| found.unwrap_or_else(|| panic!("not all of {wanted:?} in {lines:?}")))
        .map(|index| u32::try_from(index).unwrap())
        .collect()
}

fn as_in_a_patch(line: &DiffLine) -> String {
    let sign = match line.origin {
        DiffOrigin::Add => '+',
        DiffOrigin::Delete => '-',
        DiffOrigin::Context => ' ',
        DiffOrigin::NoNewline => '\\',
    };

    format!("{sign}{}", line.content.trim_end_matches('\n'))
}
