use super::*;
use crate::word_spans::{FakeClock, WORD_DIFF_BUDGET};

fn replacements(ours: &[&str], theirs: &[&str]) -> MergeRegion {
    MergeRegion::Conflict {
        ours_lines: ours.iter().map(|line| (*line).to_owned()).collect(),
        theirs_lines: theirs.iter().map(|line| (*line).to_owned()).collect(),
    }
}

fn highlighted(file_path: &str, regions: &[MergeRegion]) -> MergePresentation {
    let clock = FakeClock::stopped();
    let now = || clock.now();

    sides(file_path, regions, WordDiffBudget::timed_by(&now))
}

fn emphasis<'a>(lines: &MergeLineSpans, number: usize, ascii: &'a str) -> Vec<&'a str> {
    lines[&number]
        .iter()
        .filter(|span| span.emphasized)
        .map(|span| &ascii[span.start as usize..span.end as usize])
        .collect()
}

#[test]
fn text_files_show_the_changed_values_without_a_syntax_grammar() {
    let old = ["  accent: \"cyan\",", "  fontSize: 15,"];
    let new = ["  accent: \"amber\",", "  fontSize: 12,"];
    let MergePresentation {
        ours_spans: ours,
        theirs_spans: theirs,
        ..
    } = highlighted("theme.unknown", &[replacements(&old, &new)]);
    assert_eq!(emphasis(&ours, 1, old[0]), ["cyan"]);
    assert_eq!(emphasis(&theirs, 1, new[0]), ["amber"]);
    assert_eq!(emphasis(&ours, 2, old[1]), ["15"]);
    assert_eq!(emphasis(&theirs, 2, new[1]), ["12"]);
    assert!(
        ours.values()
            .flatten()
            .all(|span| span.syntax_class.is_empty())
    );
}

#[test]
fn separate_parsers_follow_each_side_across_conflict_boundaries() {
    let tail = "let value = 1;";
    let regions = [
        replacements(&["/*"], &["// comment"]),
        MergeRegion::Merged {
            ours_lines: vec![tail.into()],
            theirs_lines: vec![tail.into()],
            merged_lines: vec![tail.into()],
        },
    ];
    let MergePresentation {
        ours_spans: ours,
        theirs_spans: theirs,
        ..
    } = highlighted("file.ts", &regions);
    assert!(
        ours[&2]
            .iter()
            .all(|span| span.syntax_class == "syn-comment")
    );
    assert!(
        theirs[&2]
            .iter()
            .any(|span| span.syntax_class == "syn-number")
    );
}

fn assert_only_words_are_marked_after(lines: &[&str]) {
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

#[test]
fn too_many_lines_end_syntax_and_keep_words_in_later_conflicts() {
    assert_only_words_are_marked_after(&vec!["//"; MAX_LINES]);
}

#[test]
fn too_many_bytes_end_syntax_and_keep_words_in_later_conflicts() {
    let padding = format!("//{}", "x".repeat(MAX_LINE_BYTES - 2));

    assert_only_words_are_marked_after(&vec![padding.as_str(); MAX_BYTES / MAX_LINE_BYTES + 1]);
}

#[test]
fn excessive_lines_end_syntax_but_later_conflicts_still_get_word_emphasis() {
    let huge = "x".repeat(MAX_LINE_BYTES + 1);
    let regions = [
        replacements(&[&huge], &[]),
        replacements(&["const value = 15;"], &["const value = 12;"]),
    ];
    let MergePresentation {
        ours_spans: ours,
        theirs_spans: theirs,
        ..
    } = highlighted("file.ts", &regions);
    assert!(!ours.contains_key(&1));
    assert!(ours[&2].iter().all(|s| s.syntax_class.is_empty()));
    assert_eq!(emphasis(&ours, 2, "const value = 15;"), ["15"]);
    assert!(
        theirs[&1]
            .iter()
            .any(|s| s.emphasized && s.syntax_class == "syn-number")
    );
}

#[test]
fn a_spent_budget_keeps_the_syntax_and_marks_no_words() {
    let clock = FakeClock::stopped();
    let now = || clock.now();
    let mut budget = WordDiffBudget::timed_by(&now);
    budget.spend(|_| clock.advance(WORD_DIFF_BUDGET));
    let regions = [replacements(&["const value = 15;"], &["const value = 12;"])];

    let ours = sides("file.ts", &regions, budget).ours_spans;

    assert!(ours[&1].iter().any(|span| !span.syntax_class.is_empty()));
    assert!(ours[&1].iter().all(|span| !span.emphasized));
}
