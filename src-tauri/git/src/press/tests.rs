use std::ops::RangeInclusive;

use super::*;
use crate::test_versions::{
    EXACT, HEAD, IGNORING_WHITESPACE, MERGE_HEAD, head, index, merge_head, uncommitted,
    working_tree,
};

fn steps(press: &Press) -> Vec<UncommittedChange> {
    press.steps.iter().map(|step| step.change).collect()
}

fn starts(press: &Press) -> Vec<(String, Option<RangeInclusive<u32>>)> {
    press
        .starts
        .iter()
        .map(|reached| (reached.start.commit.to_string(), reached.lines.clone()))
        .collect()
}

/// The start at `commit` following each run of `lines`, first and last.
fn at(commit: &str, lines: Option<RangeInclusive<u32>>) -> (String, Option<RangeInclusive<u32>>) {
    (commit.to_owned(), lines)
}

#[test]
fn follows_a_commits_lines_from_that_commit() {
    let shown = head("a\nb\nc\n");

    let press = press(&shown, 2..=3, EXACT).unwrap();

    assert_eq!(steps(&press), []);
    assert_eq!(starts(&press), [at(HEAD, Some(2..=3))]);
}

#[test]
fn lists_the_change_that_typed_a_line_and_offers_the_file_below() {
    let shown = working_tree("a\nnew\nb\n", vec![index("a\nb\n", vec![head("a\nb\n")])]);

    let press = press(&shown, 2..=2, EXACT).unwrap();

    assert_eq!(steps(&press), [UncommittedChange::Unstaged]);
    assert_eq!(starts(&press), [at(HEAD, None)]);
}

#[test]
fn lists_a_staged_line_the_working_tree_keeps_as_shown_text() {
    let shown = working_tree(
        "a\nnew\nb\n",
        vec![index("a\nnew\nb\n", vec![head("a\nb\n")])],
    );

    let press = press(&shown, 2..=2, EXACT).unwrap();

    assert_eq!(steps(&press), [UncommittedChange::Staged]);
    assert_eq!(starts(&press), [at(HEAD, None)]);
}

#[test]
fn lists_both_changes_of_a_line_changed_and_changed_back() {
    let shown = working_tree("a\n", vec![index("A\n", vec![head("a\n")])]);

    let press = press(&shown, 1..=1, EXACT).unwrap();

    assert_eq!(
        steps(&press),
        [UncommittedChange::Unstaged, UncommittedChange::Staged]
    );
    assert_eq!(starts(&press), [at(HEAD, Some(1..=1))]);
}

#[test]
fn lists_both_changes_of_a_line_removed_and_typed_back() {
    let shown = working_tree(
        "one\na\nthree\n",
        vec![index("one\nthree\n", vec![head("one\na\nthree\n")])],
    );

    let press = press(&shown, 2..=2, EXACT).unwrap();

    assert_eq!(
        steps(&press),
        [UncommittedChange::Unstaged, UncommittedChange::Staged]
    );
    assert_eq!(starts(&press), [at(HEAD, Some(2..=2))]);
}

#[test]
fn lists_a_deletion_inside_the_selection_and_follows_the_deleted_line() {
    let committed = "1\n2\n3\n4\n5\n";
    let shown = working_tree(
        "1\n2\n4\n5\n",
        vec![index(committed, vec![head(committed)])],
    );

    let press = press(&shown, 2..=3, EXACT).unwrap();

    assert_eq!(steps(&press), [UncommittedChange::Unstaged]);
    assert_eq!(starts(&press), [at(HEAD, Some(2..=4))]);
}

#[test]
fn lists_no_deletion_just_outside_the_selection() {
    let committed = "1\n2\n3\n4\n5\n";
    let shown = working_tree(
        "1\n2\n4\n5\n",
        vec![index(committed, vec![head(committed)])],
    );

    let press = press(&shown, 3..=4, EXACT).unwrap();

    assert_eq!(steps(&press), []);
    assert_eq!(starts(&press), [at(HEAD, Some(4..=5))]);
}

#[test]
fn lists_no_deletion_just_after_the_selection() {
    let committed = "1\n2\n3\n4\n5\n";
    let shown = working_tree(
        "1\n2\n3\n5\n",
        vec![index(committed, vec![head(committed)])],
    );

    let press = press(&shown, 1..=2, EXACT).unwrap();

    assert_eq!(steps(&press), []);
    assert_eq!(starts(&press), [at(HEAD, Some(1..=2))]);
}

#[test]
fn follows_a_staged_deletion_between_the_lines_an_unstaged_hunk_replaced() {
    let committed = "1\n2\n3\n4\n5\n";
    let shown = working_tree(
        "1\nX\n5\n",
        vec![index("1\n2\n4\n5\n", vec![head(committed)])],
    );

    let press = press(&shown, 2..=2, EXACT).unwrap();

    assert_eq!(
        steps(&press),
        [UncommittedChange::Unstaged, UncommittedChange::Staged]
    );
    assert_eq!(starts(&press), [at(HEAD, Some(2..=4))]);
}

#[test]
fn lists_no_staged_deletion_just_after_the_lines_an_unstaged_hunk_replaced() {
    let committed = "1\n2\n3\n4\n5\n";
    let shown = working_tree(
        "1\nX\n5\n",
        vec![index("1\n2\n3\n5\n", vec![head(committed)])],
    );

    let press = press(&shown, 2..=2, EXACT).unwrap();

    assert_eq!(steps(&press), [UncommittedChange::Unstaged]);
    assert_eq!(starts(&press), [at(HEAD, Some(2..=3))]);
}

#[test]
fn lists_no_staged_deletion_just_before_the_lines_an_unstaged_hunk_replaced() {
    let committed = "1\n2\n3\n4\n5\n";
    let shown = working_tree(
        "1\nX\n5\n",
        vec![index("1\n3\n4\n5\n", vec![head(committed)])],
    );

    let press = press(&shown, 2..=2, EXACT).unwrap();

    assert_eq!(steps(&press), [UncommittedChange::Unstaged]);
    assert_eq!(starts(&press), [at(HEAD, Some(3..=4))]);
}

#[test]
fn lists_a_staged_block_a_line_was_typed_just_above() {
    let shown = working_tree(
        "a\nX\nB\nc\n",
        vec![index("a\nB\nc\n", vec![head("a\nc\n")])],
    );

    let press = press(&shown, 2..=2, EXACT).unwrap();

    assert_eq!(
        steps(&press),
        [UncommittedChange::Unstaged, UncommittedChange::Staged]
    );
}

#[test]
fn lists_a_staged_block_a_line_was_typed_just_below() {
    let shown = working_tree(
        "a\nB\nX\nc\n",
        vec![index("a\nB\nc\n", vec![head("a\nc\n")])],
    );

    let press = press(&shown, 3..=3, EXACT).unwrap();

    assert_eq!(
        steps(&press),
        [UncommittedChange::Unstaged, UncommittedChange::Staged]
    );
}

#[test]
fn lists_no_staged_block_a_line_away_from_a_typed_line() {
    let shown = working_tree(
        "a\nB\nc\nX\n",
        vec![index("a\nB\nc\n", vec![head("a\nc\n")])],
    );

    let press = press(&shown, 4..=4, EXACT).unwrap();

    assert_eq!(steps(&press), [UncommittedChange::Unstaged]);
}

#[test]
fn lists_only_the_label_of_a_change_with_nothing_below() {
    let shown = uncommitted(UncommittedChange::Untracked, "a\nb\n", Vec::new());

    let press = press(&shown, 1..=2, EXACT).unwrap();

    assert_eq!(steps(&press), [UncommittedChange::Untracked]);
    assert_eq!(starts(&press), []);
}

#[test]
fn follows_a_reindented_line_to_its_commit_when_whitespace_is_ignored() {
    let shown = working_tree("    a\nb\n", vec![head("a\nb\n")]);

    let press = press(&shown, 1..=1, IGNORING_WHITESPACE).unwrap();

    assert_eq!(steps(&press), []);
    assert_eq!(starts(&press), [at(HEAD, Some(1..=1))]);
}

mod when_the_lines_are_no_range_of_the_version {
    use super::*;

    #[test]
    fn refuses_a_range_from_line_zero() {
        assert_eq!(refusal_of(0..=1), Code::InvalidRange);
    }

    #[test]
    fn refuses_a_range_that_ends_before_it_starts() {
        assert_eq!(refusal_of(RangeInclusive::new(2, 1)), Code::InvalidRange);
    }

    #[test]
    fn refuses_a_range_past_the_last_line() {
        assert_eq!(refusal_of(1..=3), Code::InvalidRange);
    }

    fn refusal_of(lines: RangeInclusive<u32>) -> Code {
        let two_lines = working_tree("a\nb\n", vec![head("a\n")]);

        press(&two_lines, lines, EXACT).unwrap_err().code
    }
}

#[test]
fn passes_a_position_by_a_hunk_another_version_below_keeps_the_lines_of() {
    let stashed = uncommitted(
        UncommittedChange::Stashed,
        "a\nb\n",
        vec![head("a\nb\nGONE\n")],
    );
    let merged = index(
        "a\ntheirs\nb\n",
        vec![stashed, merge_head("a\ntheirs\nb\n")],
    );

    let press = press(&merged, 2..=3, EXACT).unwrap();

    assert_eq!(steps(&press), []);
    assert_eq!(
        starts(&press),
        [at(HEAD, Some(2..=2)), at(MERGE_HEAD, Some(2..=2))]
    );
}

#[test]
fn passes_a_position_after_a_replacement_another_version_below_keeps_by_its_end() {
    let stashed = uncommitted(
        UncommittedChange::Stashed,
        "a\nOLD\nb\n",
        vec![head("a\nOLD\nGONE\nb\n")],
    );
    let merged = index(
        "a\ntheirs\nb\n",
        vec![stashed, merge_head("a\ntheirs\nb\n")],
    );

    let press = press(&merged, 2..=3, EXACT).unwrap();

    assert_eq!(steps(&press), [UncommittedChange::Stashed]);
    assert_eq!(
        starts(&press),
        [at(HEAD, Some(3..=4)), at(MERGE_HEAD, Some(2..=2))]
    );
}

mod during_a_merge {
    use super::*;

    #[test]
    fn follows_a_merged_in_line_from_the_merged_commit_alone() {
        let merged = index(
            "a\ntheirs\nb\n",
            vec![head("a\nb\n"), merge_head("a\ntheirs\nb\n")],
        );
        let shown = working_tree("a\ntheirs\nb\n", vec![merged]);

        let press = press(&shown, 2..=2, EXACT).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(starts(&press), [at(MERGE_HEAD, Some(2..=2))]);
    }

    #[test]
    fn lists_no_hunk_for_a_selection_around_a_merged_in_line() {
        let merged = index(
            "a\ntheirs\nb\n",
            vec![head("a\nb\n"), merge_head("a\ntheirs\nb\n")],
        );
        let shown = working_tree("a\ntheirs\nb\n", vec![merged]);

        let press = press(&shown, 1..=3, EXACT).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(
            starts(&press),
            [at(HEAD, Some(1..=2)), at(MERGE_HEAD, Some(2..=2))]
        );
    }

    #[test]
    fn follows_no_line_the_merged_commit_replaced_beside_the_selection() {
        let merged = index(
            "a\ntheirs\nc\n",
            vec![head("a\nb\nc\n"), merge_head("a\ntheirs\nc\n")],
        );
        let shown = working_tree("a\ntheirs\nc\n", vec![merged]);

        let press = press(&shown, 1..=2, EXACT).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(
            starts(&press),
            [at(HEAD, Some(1..=1)), at(MERGE_HEAD, Some(2..=2))]
        );
    }

    #[test]
    fn lists_a_staged_deletion_of_a_line_both_sides_had() {
        let merged = index("a\nc\n", vec![head("a\nb\nc\n"), merge_head("a\nb\nc\n")]);
        let shown = working_tree("a\nc\n", vec![merged]);

        let press = press(&shown, 1..=2, EXACT).unwrap();

        assert_eq!(steps(&press), [UncommittedChange::Staged]);
        assert_eq!(
            starts(&press),
            [at(HEAD, Some(1..=3)), at(MERGE_HEAD, Some(2..=2))]
        );
    }

    #[test]
    fn follows_one_block_over_a_line_the_merged_commit_deleted() {
        let merged = index("a\nc\n", vec![head("a\nb\nc\n"), merge_head("a\nc\n")]);
        let shown = working_tree("a\nc\n", vec![merged]);

        let press = press(&shown, 1..=2, EXACT).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(
            starts(&press),
            [at(HEAD, Some(1..=3)), at(MERGE_HEAD, None)]
        );
    }

    #[test]
    fn follows_one_block_over_a_line_the_merged_commit_replaced() {
        let merged = index(
            "a\ntheirs\nc\n",
            vec![head("a\nb\nc\n"), merge_head("a\ntheirs\nc\n")],
        );
        let shown = working_tree("a\ntheirs\nc\n", vec![merged]);

        let press = press(&shown, 1..=3, EXACT).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(
            starts(&press),
            [at(HEAD, Some(1..=3)), at(MERGE_HEAD, Some(2..=2))]
        );
    }

    #[test]
    fn follows_one_block_over_a_kept_line_between_merged_in_lines() {
        let merged = index(
            "a\nt1\nb\nt2\nc\n",
            vec![head("a\nb\nc\n"), merge_head("a\nt1\nb\nt2\nc\n")],
        );
        let shown = working_tree("a\nt1\nb\nt2\nc\n", vec![merged]);

        let press = press(&shown, 1..=5, EXACT).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(
            starts(&press),
            [at(HEAD, Some(1..=3)), at(MERGE_HEAD, Some(2..=4))]
        );
    }

    #[test]
    fn lists_no_hunk_between_lines_each_side_brought() {
        let merged = index(
            "a\ntheirs\nb\n",
            vec![head("a\nb\n"), merge_head("a\ntheirs\n")],
        );
        let shown = working_tree("a\ntheirs\nb\n", vec![merged]);

        let press = press(&shown, 1..=3, EXACT).unwrap();

        assert_eq!(steps(&press), []);
        assert_eq!(
            starts(&press),
            [at(HEAD, Some(1..=2)), at(MERGE_HEAD, Some(2..=2))]
        );
    }

    #[test]
    fn follows_a_resolved_line_from_each_side_it_replaced() {
        // The merged commit's diff has a hunk of its own before the resolution,
        // which the staged view does not draw.
        let merged = index(
            "a\nb\nresolved\n",
            vec![head("a\nb\nours\n"), merge_head("A\nb\ntheirs\n")],
        );
        let shown = working_tree("a\nb\nresolved\n", vec![merged]);

        let press = press(&shown, 3..=3, EXACT).unwrap();

        assert_eq!(steps(&press), [UncommittedChange::Staged]);
        assert_eq!(
            starts(&press),
            [at(HEAD, Some(3..=3)), at(MERGE_HEAD, Some(3..=3))]
        );
    }
}
