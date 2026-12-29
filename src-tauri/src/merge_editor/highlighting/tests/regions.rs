use trunk_git::conflicted_file::MergeRegion;
use trunk_git::widen;

use crate::merge_editor::highlighting::{MergeLineSpans, MergePresentation, sides};
use crate::syntax::FileName;
use crate::word_spans::{FakeClock, WordDiffBudget};

pub(super) fn replacements(ours: &[&str], theirs: &[&str]) -> MergeRegion {
    MergeRegion::Conflict {
        ours_lines: ours.iter().map(|line| (*line).to_owned()).collect(),
        theirs_lines: theirs.iter().map(|line| (*line).to_owned()).collect(),
    }
}

pub(super) fn merged_by_git(ours: &[&str], theirs: &[&str]) -> MergeRegion {
    MergeRegion::Merged {
        ours_lines: ours.iter().map(|line| (*line).to_owned()).collect(),
        theirs_lines: theirs.iter().map(|line| (*line).to_owned()).collect(),
        merged_lines: Vec::new(),
    }
}

pub(super) fn highlighted(file_path: &str, regions: &[MergeRegion]) -> MergePresentation {
    let clock = FakeClock::stopped();
    let now = || clock.now();

    sides(
        FileName::of(file_path),
        regions,
        WordDiffBudget::timed_by(&now),
    )
    .unwrap()
}

pub(super) fn emphasis<'a>(lines: &MergeLineSpans, number: usize, ascii: &'a str) -> Vec<&'a str> {
    lines[&number]
        .iter()
        .filter(|span| span.emphasized)
        .map(|span| &ascii[widen::indexes(span.start..span.end)])
        .collect()
}

pub(super) fn assert_only_words_are_marked_after(lines: &[&str]) {
    let old = "const value = 15;";
    let last = lines.len() + 1;
    let regions = [
        replacements(lines, &[]),
        replacements(&[old], &["const value = 12;"]),
    ];

    let ours = highlighted("file.ts", &regions).ours_spans;

    assert!(ours[&last].iter().all(|span| span.syntax_class.is_empty()));
    assert_eq!(emphasis(&ours, last, old), ["15"]);
}
