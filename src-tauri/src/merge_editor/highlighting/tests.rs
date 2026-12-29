mod regions;

use super::*;
use crate::word_spans::{FakeClock, WORD_DIFF_BUDGET};
use regions::{
    assert_only_words_are_marked_after, emphasis, highlighted, merged_by_git, replacements,
};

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
fn a_line_only_one_side_added_leaves_the_words_above_it_marked() {
    let old = ["  openFileHistoryOf: undefined,"];
    let new = ["  openFileHistoryOf: null,", "  tallies: new Map(),"];

    let sides = highlighted("theme.unknown", &[replacements(&old, &new)]);

    assert_eq!(emphasis(&sides.ours_spans, 1, old[0]), ["undefined"]);
    assert_eq!(emphasis(&sides.theirs_spans, 1, new[0]), ["null"]);
    assert!(!sides.theirs_spans.contains_key(&2));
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

#[test]
fn too_many_lines_end_syntax_and_keep_words_in_later_conflicts() {
    assert_only_words_are_marked_after(&vec!["//"; MAX_LINES]);
}

#[test]
fn too_many_bytes_end_syntax_and_keep_words_in_later_conflicts() {
    let padding = format!("//{}", "x".repeat(998));

    assert_only_words_are_marked_after(&vec![padding.as_str(); MAX_BYTES / padding.len() + 1]);
}

#[test]
fn a_line_too_long_to_colour_leaves_later_conflicts_coloured() {
    let minified = "x".repeat(10_000);
    let regions = [
        replacements(&[&minified], &[]),
        replacements(&["const value = 15;"], &["const value = 12;"]),
    ];

    let ours = highlighted("file.ts", &regions).ours_spans;

    assert!(!ours.contains_key(&1));
    assert_eq!(emphasis(&ours, 2, "const value = 15;"), ["15"]);
    assert!(
        ours[&2]
            .iter()
            .any(|span| span.emphasized && span.syntax_class == "syn-number")
    );
}

#[test]
fn a_spent_budget_keeps_the_syntax_and_marks_no_words() {
    let clock = FakeClock::stopped();
    let now = || clock.now();
    let mut budget = WordDiffBudget::timed_by(&now);
    budget.spend(|_| clock.advance(WORD_DIFF_BUDGET));
    let regions = [replacements(&["const value = 15;"], &["const value = 12;"])];

    let ours = sides(FileName::of("file.ts"), &regions, budget)
        .unwrap()
        .ours_spans;

    assert!(ours[&1].iter().any(|span| !span.syntax_class.is_empty()));
    assert!(ours[&1].iter().all(|span| !span.emphasized));
}

mod in_text_git_merged {
    use super::*;

    #[test]
    fn the_lines_below_an_insertion_pair_with_their_own_copies() {
        let regions = [merged_by_git(
            &["export {", "  owner,", "  admin,", "}"],
            &["export {", "  admin,", "}"],
        )];

        let partners = highlighted("roles.ts", &regions).partners;

        assert_eq!(partners[&0], [Some(0), None, Some(1), Some(2)]);
    }

    #[test]
    fn an_edited_line_pairs_with_the_line_it_was_rather_than_with_the_one_added_above_it() {
        let regions = [merged_by_git(
            &["{", "  accent: \"cyan\",", "}"],
            &["{", "  // brand", "  accent: \"amber\",", "}"],
        )];

        let partners = highlighted("theme.ts", &regions).partners;

        assert_eq!(partners[&0], [Some(0), Some(2), Some(3)]);
    }

    #[test]
    fn lines_past_the_word_diffs_budget_pair_by_position() {
        let long = "x".repeat(1_000);
        let regions = [merged_by_git(
            &["{", &long, "}"],
            &["{", "short", "added", "}"],
        )];

        let partners = highlighted("theme.ts", &regions).partners;

        assert_eq!(partners[&0], [Some(0), Some(1), Some(3)]);
    }

    #[test]
    fn sides_that_agree_need_no_partners() {
        let regions = [merged_by_git(&["one", "two"], &["one", "two"])];

        assert!(highlighted("notes.txt", &regions).partners.is_empty());
    }
}
