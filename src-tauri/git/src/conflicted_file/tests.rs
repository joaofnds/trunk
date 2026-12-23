mod git_merges;
mod regions;

use super::{MergeRegion, ReadError, Side, Sides, regions, unmerged_regions};
use git_merges::{Lcg, merge, text};
use regions::{MARKER_SIZE, conflicts, lines, merged_output, pane, taking};

#[test]
fn every_merge_git_writes_reads_back_as_both_sides_and_both_resolutions() {
    let mut generator = Lcg(7);
    for case in 0..2_000 {
        let base = generator.file();
        let ours = text(&generator.edit(&base), generator.ends_in_newline());
        let theirs = text(&generator.edit(&base), generator.ends_in_newline());
        let base = text(&base, generator.ends_in_newline());
        let style = case % 3;
        let working = merge(&base, &ours, &theirs, |options| {
            options.style_diff3(style == 1).style_zdiff3(style == 2);
        });
        let favoring = |favor| {
            merge(&base, &ours, &theirs, |options| {
                options.favor(favor);
            })
        };

        let regions = regions(
            Sides {
                ours: &ours,
                theirs: &theirs,
            },
            &working,
            MARKER_SIZE,
        )
        .unwrap();

        let found = (
            pane(&regions, Side::Ours),
            pane(&regions, Side::Theirs),
            taking(&regions, Side::Ours),
            taking(&regions, Side::Theirs),
        );
        let wanted = (
            ours.clone(),
            theirs.clone(),
            favoring(git2::FileFavor::Ours),
            favoring(git2::FileFavor::Theirs),
        );
        assert_eq!(
            found, wanted,
            "case {case}: base {base:?} ours {ours:?} theirs {theirs:?} working {working:?}"
        );
    }
}

#[test]
fn a_file_git_merged_cleanly_reads_as_the_file_git_wrote_beside_both_sides() {
    let ours = "d\ndx0\ne\nb\na\na\nc\nb\nb\na\n";
    let theirs = "d\ne\nb\ndy\na\n}\nc\nb\na\na\n";
    let working = "d\ndx0\ne\nb\ndy\na\nc\nb\na\n";

    let regions = regions(Sides { ours, theirs }, working, MARKER_SIZE).unwrap();

    assert_eq!(
        (
            merged_output(&regions),
            pane(&regions, Side::Ours),
            pane(&regions, Side::Theirs),
        ),
        (working.to_owned(), ours.to_owned(), theirs.to_owned())
    );
}

#[test]
fn a_conflict_holds_each_sides_lines() {
    let ours = "top\nmine\nbottom\n";
    let theirs = "top\nyours\nbottom\n";
    let working = "top\n<<<<<<< HEAD\nmine\n=======\nyours\n>>>>>>> feature\nbottom\n";

    let regions = regions(Sides { ours, theirs }, working, MARKER_SIZE).unwrap();

    assert_eq!(
        regions,
        [
            MergeRegion::Merged {
                ours_lines: lines("top"),
                theirs_lines: lines("top"),
                merged_lines: lines("top"),
            },
            MergeRegion::Conflict {
                ours_lines: lines("mine"),
                theirs_lines: lines("yours"),
            },
            MergeRegion::Merged {
                ours_lines: lines("bottom\n"),
                theirs_lines: lines("bottom\n"),
                merged_lines: lines("bottom\n"),
            },
        ]
    );
}

#[test]
fn the_base_of_a_diff3_conflict_belongs_to_neither_side() {
    let working =
        "top\n<<<<<<< HEAD\nmine\n||||||| base\nold\n=======\nyours\n>>>>>>> feature\nbottom\n";

    let regions = regions(
        Sides {
            ours: "top\nmine\nbottom\n",
            theirs: "top\nyours\nbottom\n",
        },
        working,
        MARKER_SIZE,
    )
    .unwrap();

    assert_eq!(conflicts(&regions), [(lines("mine"), lines("yours"))]);
}

#[test]
fn a_line_the_user_removed_after_a_conflict_stays_in_the_side_that_has_it() {
    let ours = "top\nmine\nkept\nbottom\n";
    let working = "top\n<<<<<<< HEAD\nmine\n=======\nyours\n>>>>>>> feature\nbottom\n";

    let regions = regions(
        Sides {
            ours,
            theirs: "top\nyours\nkept\nbottom\n",
        },
        working,
        MARKER_SIZE,
    )
    .unwrap();

    assert_eq!(pane(&regions, Side::Ours), ours);
}

#[test]
fn a_conflict_that_never_closes_is_refused() {
    let working = "top\n<<<<<<< HEAD\nmine\n=======\nyours\nbottom\n";

    let read = regions(
        Sides {
            ours: "top\nmine\nbottom\n",
            theirs: "top\nyours\nbottom\n",
        },
        working,
        MARKER_SIZE,
    );

    assert!(matches!(read, Err(ReadError::UnclosedConflict)));
}

#[test]
fn markers_of_the_default_size_are_read_when_the_attributes_name_another() {
    let working = "top\n<<<<<<< HEAD\nmine\n=======\nyours\n>>>>>>> feature\nbottom\n";

    let regions = regions(
        Sides {
            ours: "top\nmine\nbottom\n",
            theirs: "top\nyours\nbottom\n",
        },
        working,
        3,
    )
    .unwrap();

    assert_eq!(conflicts(&regions), [(lines("mine"), lines("yours"))]);
}

#[test]
fn a_file_git_did_not_merge_is_one_conflict_between_the_sides() {
    let ours = "top\nmine\nmore\nbottom\n";
    let theirs = "top\nyours\nbottom\n";

    let regions = unmerged_regions(Sides { ours, theirs }).unwrap();

    assert_eq!(
        regions,
        [
            MergeRegion::Merged {
                ours_lines: lines("top"),
                theirs_lines: lines("top"),
                merged_lines: lines("top"),
            },
            MergeRegion::Conflict {
                ours_lines: lines("mine\nmore"),
                theirs_lines: lines("yours"),
            },
            MergeRegion::Merged {
                ours_lines: lines("bottom\n"),
                theirs_lines: lines("bottom\n"),
                merged_lines: lines("bottom\n"),
            },
        ]
    );
}

#[test]
fn a_conflict_that_ends_a_file_without_a_newline_resolves_without_one() {
    let working = "<<<<<<< HEAD\nmine\n=======\nyours\n>>>>>>> feature\n";

    let regions = regions(
        Sides {
            ours: "mine",
            theirs: "yours",
        },
        working,
        MARKER_SIZE,
    )
    .unwrap();

    assert_eq!(
        (taking(&regions, Side::Ours), taking(&regions, Side::Theirs)),
        ("mine".to_owned(), "yours".to_owned())
    );
}

/// Inside the conflict, the newline both sides end on would be taken once per
/// side, so taking both sides would leave a blank line between them.
#[test]
fn a_newline_both_sides_end_on_stays_out_of_the_last_conflict() {
    let working = "<<<<<<< HEAD\nmine\n=======\nyours\n>>>>>>> feature\n";

    let regions = regions(
        Sides {
            ours: "mine\n",
            theirs: "yours\n",
        },
        working,
        MARKER_SIZE,
    )
    .unwrap();

    assert_eq!(conflicts(&regions), [(lines("mine"), lines("yours"))]);
}

#[test]
fn a_conflict_reads_through_windows_line_endings() {
    let working =
        "top\r\n<<<<<<< HEAD\r\nmine\r\n=======\r\nyours\r\n>>>>>>> feature\r\nbottom\r\n";

    let regions = regions(
        Sides {
            ours: "top\r\nmine\r\nbottom\r\n",
            theirs: "top\r\nyours\r\nbottom\r\n",
        },
        working,
        MARKER_SIZE,
    )
    .unwrap();

    assert_eq!(conflicts(&regions), [(lines("mine\r"), lines("yours\r"))]);
}

mod when_a_line_looks_like_a_marker {
    use super::{MARKER_SIZE, Sides, conflicts, lines, regions};

    #[test]
    fn a_marker_run_followed_by_more_text_is_content() {
        let working =
            "top\n<<<<<<< HEAD\nmine\n=======x\n=======\nyours\n>>>>>>> feature\nbottom\n";

        let regions = regions(
            Sides {
                ours: "top\nmine\n=======x\nbottom\n",
                theirs: "top\nyours\nbottom\n",
            },
            working,
            MARKER_SIZE,
        )
        .unwrap();

        assert_eq!(
            conflicts(&regions),
            [(lines("mine\n=======x"), lines("yours"))]
        );
    }

    #[test]
    fn a_run_of_another_size_is_content() {
        let working =
            "top\n<<<<<<<<< HEAD\nmine\n=======\n=========\nyours\n>>>>>>>>> feature\nbottom\n";

        let regions = regions(
            Sides {
                ours: "top\nmine\n=======\nbottom\n",
                theirs: "top\nyours\nbottom\n",
            },
            working,
            9,
        )
        .unwrap();

        assert_eq!(
            conflicts(&regions),
            [(lines("mine\n======="), lines("yours"))]
        );
    }
}
