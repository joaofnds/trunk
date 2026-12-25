//! A conflicted file git checked out with carriage returns the index does not hold, as
//! `core.autocrlf` and `eol=crlf` have it do.

use trunk_git::conflicted_file::MergeRegion;
use trunk_lib::merge_editor::{MergeBaseSelection, MergeBaseView, ShownBase};

use crate::common::context::TestContext;
use crate::fixtures::conflicts::{
    Versions, check_out_with_carriage_returns, conflicted_between, lines,
};

const ONE_LINE: Versions<'_> = Versions {
    base: "base\n",
    ours: "ours\n",
    theirs: "theirs\n",
};

#[test]
fn the_lines_around_a_conflict_stay_beside_what_git_merged() {
    let ctx = conflicted_between(&Versions {
        base: "one\ntwo\nthree\nbase\nfour\n",
        ours: "one\nthree\nours\nfour\nfive\n",
        theirs: "zero\none\ntwo\nthree\ntheirs\nfour\n",
    });
    check_out_with_carriage_returns(
        &ctx,
        "zero\none\nthree\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> feature\nfour\nfive\n",
    );

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    assert_eq!(
        sides.regions,
        [
            MergeRegion::Merged {
                ours_lines: lines("one\r\nthree\r"),
                theirs_lines: lines("zero\r\none\r\ntwo\r\nthree\r"),
                merged_lines: lines("zero\r\none\r\nthree\r"),
            },
            MergeRegion::Conflict {
                ours_lines: lines("ours\r"),
                theirs_lines: lines("theirs\r"),
            },
            MergeRegion::Merged {
                ours_lines: lines("four\r\nfive\r\n"),
                theirs_lines: lines("four\r\n"),
                merged_lines: lines("four\r\nfive\r\n"),
            },
        ]
    );
}

/// Git ends its closing marker with a line ending whatever the sides end with, so the
/// carriage return in it is no part of a side that has no final newline.
#[test]
fn a_side_without_a_final_newline_ends_without_a_carriage_return() {
    let ctx = conflicted_between(&Versions {
        base: "base",
        ours: "ours",
        theirs: "theirs\n",
    });
    check_out_with_carriage_returns(
        &ctx,
        "<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> feature\n",
    );

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    assert_eq!(
        sides.regions,
        [MergeRegion::Conflict {
            ours_lines: lines("ours"),
            theirs_lines: lines("theirs\r\n"),
        }]
    );
}

#[test]
fn a_file_git_did_not_merge_is_one_conflict() {
    let ctx = TestContext::builder()
        .with_file(".gitattributes", "file.txt -merge\n")
        .with_file("file.txt", ONE_LINE.base)
        .with_commit("base")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", ONE_LINE.theirs)
        .with_commit("feature")
        .checkout("main")
        .with_file("file.txt", ONE_LINE.ours)
        .with_commit("main")
        .with_conflict("feature")
        .build();
    check_out_with_carriage_returns(&ctx, ONE_LINE.ours);

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    assert_eq!(
        sides.regions[0],
        MergeRegion::Conflict {
            ours_lines: lines("ours\r"),
            theirs_lines: lines("theirs\r"),
        }
    );
}

#[test]
fn a_side_shown_whole_is_named_for_its_branch() {
    let ctx = conflicted_between(&ONE_LINE);
    check_out_with_carriage_returns(
        &ctx,
        "<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> feature\n",
    );

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    assert_eq!(sides.current_label.as_deref(), Some("main"));
}

#[test]
fn the_base_git_wrote_between_the_sides_is_the_one_shown() {
    let ctx = conflicted_between(&ONE_LINE);
    check_out_with_carriage_returns(
        &ctx,
        "<<<<<<< HEAD\nours\n||||||| base\nbase\n=======\ntheirs\n>>>>>>> feature\n",
    );
    let sides = ctx.get_merge_sides("file.txt").unwrap();

    let base = MergeBaseView::read(
        &ctx.repo(),
        ShownBase {
            file: "file.txt",
            blob: sides.base_oid.unwrap(),
        },
        &MergeBaseSelection {
            ordinal: 0,
            ours: lines("ours\r"),
            theirs: lines("theirs\r"),
        },
    )
    .unwrap();

    assert!(matches!(base, MergeBaseView::Conflict(text) if text == "base\r"));
}
