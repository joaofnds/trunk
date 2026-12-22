use crate::error::Code;
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use git2::Oid;

use super::{Diff, MAX_RANGES, Press, press, ranges};
use crate::line_origin::{
    HistoryStart, Hunk, OriginOptions, UncommittedChange, UncommittedVersion, Version, hunks,
};

const EXACT: OriginOptions = OriginOptions {
    ignore_whitespace: false,
};
const IGNORING_WHITESPACE: OriginOptions = OriginOptions {
    ignore_whitespace: true,
};
const HEAD: &str = "1111111111111111111111111111111111111111";
const MERGE_HEAD: &str = "2222222222222222222222222222222222222222";

fn start(commit: &str, text: &str) -> Version {
    Version::Start(HistoryStart {
        commit: Oid::from_str(commit).unwrap(),
        path: "f".to_owned(),
        text: text.as_bytes().to_vec(),
    })
}

fn head(text: &str) -> Version {
    start(HEAD, text)
}

fn merge_head(text: &str) -> Version {
    start(MERGE_HEAD, text)
}

fn uncommitted(change: UncommittedChange, text: &str, below: Vec<Version>) -> Version {
    Version::Uncommitted(UncommittedVersion {
        text: text.as_bytes().to_vec(),
        change,
        below,
    })
}

fn index(text: &str, below: Vec<Version>) -> Version {
    uncommitted(UncommittedChange::Staged, text, below)
}

fn working_tree(text: &str, below: Vec<Version>) -> Version {
    uncommitted(UncommittedChange::Unstaged, text, below)
}

fn steps(press: &Press) -> Vec<UncommittedChange> {
    press.steps.iter().map(|step| step.change).collect()
}

fn starts(press: &Press) -> Vec<(String, Option<RangeInclusive<u32>>)> {
    press
        .starts
        .iter()
        .map(|start| (start.commit.to_string(), start.lines.clone()))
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

#[test]
fn consecutive_lines_join_into_one_range() {
    let lines = BTreeSet::from([1, 2, 3, 7, 9, 10]);

    assert_eq!(ranges(&lines), [1..=3, 7..=7, 9..=10]);
}

#[test]
fn too_many_ranges_join_into_one_span() {
    let max = u32::try_from(MAX_RANGES).unwrap();
    let lines: BTreeSet<u32> = (0..=max).map(|n| n * 2 + 1).collect();

    let joined: Vec<_> = std::iter::once(1..=max * 2 + 1).collect();
    assert_eq!(ranges(&lines), joined);
}

mod file_history_starts {
    use super::super::file_history_starts;
    use super::*;

    fn starts_of(version: &Version) -> Vec<String> {
        file_history_starts(version)
            .unwrap()
            .into_iter()
            .map(|(commit, _)| commit.to_string())
            .collect()
    }

    #[test]
    fn starts_from_a_shown_commit() {
        assert_eq!(starts_of(&head("a\n")), [HEAD]);
    }

    #[test]
    fn starts_only_from_the_commits_that_hold_a_line() {
        let merged = index("a\nb\n", vec![head("a\nb\n"), merge_head("x\n")]);

        assert_eq!(starts_of(&working_tree("a\nb\n", vec![merged])), [HEAD]);
    }

    #[test]
    fn starts_from_every_commit_below_a_file_no_commit_holds_a_line_of() {
        let merged = index("x\n", vec![head("a\n"), merge_head("b\n")]);

        assert_eq!(
            starts_of(&working_tree("y\n", vec![merged])),
            [HEAD, MERGE_HEAD]
        );
    }

    #[test]
    fn starts_from_nothing_below_an_untracked_file() {
        let shown = uncommitted(UncommittedChange::Untracked, "a\n", Vec::new());

        assert_eq!(starts_of(&shown), Vec::<String>::new());
    }
}

#[test]
fn refuses_lines_that_are_no_range_of_the_version() {
    let shown = working_tree("a\nb\n", vec![head("a\n")]);

    for lines in [0..=1, RangeInclusive::new(2, 1), 1..=3] {
        let error = press(&shown, lines, EXACT).unwrap_err();
        assert_eq!(error.code, Code::InvalidRange);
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

/// The walk's lookups, as one scan over every hunk, which is too slow for a
/// large file but plainly right.
mod scanned {
    use super::Hunk;

    pub fn adding(diff: &[Hunk], line: u32) -> Option<usize> {
        diff.iter().position(|hunk| {
            hunk.new_lines > 0 && hunk.new_start <= line && line < hunk.new_start + hunk.new_lines
        })
    }

    pub fn touching(diff: &[Hunk], position: u32) -> Option<usize> {
        diff.iter().position(|hunk| {
            if hunk.new_lines == 0 {
                position == hunk.new_start
            } else {
                hunk.new_start - 1 <= position && position < hunk.new_start + hunk.new_lines
            }
        })
    }

    pub fn old_of(diff: &[Hunk], new: u32) -> u32 {
        let before = diff.iter().filter(|hunk| {
            if hunk.new_lines == 0 {
                hunk.new_start < new
            } else {
                hunk.new_start + hunk.new_lines <= new
            }
        });
        let (removed, added) = before.fold((0, 0), |(removed, added), hunk| {
            (removed + hunk.old_lines, added + hunk.new_lines)
        });
        new - added + removed
    }
}

#[test]
fn finds_each_hunk_as_a_scan_over_every_hunk_does() {
    // Every text of up to five lines drawn from two, against every other.
    let texts: Vec<String> = (0..=5u32)
        .flat_map(|length| {
            (0..1u32 << length).map(move |bits| {
                (0..length)
                    .map(|line| if bits >> line & 1 == 1 { "a\n" } else { "b\n" })
                    .collect()
            })
        })
        .collect();

    for old in &texts {
        for new in &texts {
            let found = hunks(old.as_bytes(), new.as_bytes(), EXACT).unwrap();
            let diff = Diff::new(found.clone());
            let lines = u32::try_from(new.lines().count()).unwrap();
            for at in 0..=lines + 1 {
                let case = format!("{old:?} -> {new:?} at {at}");
                assert_eq!(diff.adding(at), scanned::adding(&found, at), "{case}");
                assert_eq!(diff.touching(at), scanned::touching(&found, at), "{case}");
                if scanned::adding(&found, at).is_none() {
                    assert_eq!(diff.old_of(at), scanned::old_of(&found, at), "{case}");
                }
            }
        }
    }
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
