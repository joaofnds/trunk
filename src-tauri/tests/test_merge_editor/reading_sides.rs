use trunk_git::conflicted_file::MergeRegion;
use trunk_git::error::Code;
use trunk_lib::merge_editor::{
    MergeBaseSelection, MergeBaseView, MergeReadPurpose, MergeSides, ShownBase,
};

use crate::common::conflicts::conflicted_file_txt;
use crate::common::context::TestContext;
use crate::fixtures::conflicts::lines;

#[test]
fn merge_sides_highlight_the_displayed_code_and_the_changed_shortcut() {
    let path = "shortcuts.ts";
    let ctx = TestContext::builder()
        .with_file(path, "const shortcut = 'Ctrl+A';")
        .with_commit("base")
        .with_branch("feature")
        .checkout("feature")
        .with_file(path, "const shortcut = 'Ctrl+K';")
        .with_commit("feature")
        .checkout("main")
        .with_file(path, "const shortcut = 'Ctrl+F';")
        .with_commit("main")
        .with_conflict("feature")
        .build();
    // A user edited both marker sections, including an extra line only on
    // Current. Span positions must follow that working text.
    let current = "const shortcut = '🌍 Ctrl+O';";
    let incoming = "const shortcut = '🌍 Ctrl+K';";
    let working =
        format!("<<<<<<< HEAD\n// local edit\n{current}\n=======\n{incoming}\n>>>>>>> feature\n");
    std::fs::write(ctx.repo_path().join(path), &working).unwrap();

    let sides = ctx.get_merge_sides(path).unwrap();
    assert_eq!(sides.presentation.conflict_partners[&0], [None, Some(0)]);
    assert_marks_only_the_key(&sides.presentation.ours_spans[&2], current, "O");
    assert_marks_only_the_key(&sides.presentation.theirs_spans[&1], incoming, "K");
    assert!(
        sides.presentation.ours_spans[&1]
            .iter()
            .any(|s| s.syntax_class == "syn-comment")
    );
    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join(path)).unwrap(),
        working
    );
    assert!(ctx.repo().index().unwrap().has_conflicts());
}

fn assert_marks_only_the_key(spans: &[trunk_lib::syntax::MergedSpan], line: &str, key: &str) {
    let units: Vec<u16> = line.encode_utf16().collect();
    let text = |span: &trunk_lib::syntax::MergedSpan| {
        String::from_utf16(&units[span.start as usize..span.end as usize]).unwrap()
    };

    let emphasized: String = spans.iter().filter(|s| s.emphasized).map(text).collect();
    assert_eq!(emphasized, key);
    assert!(
        spans
            .iter()
            .any(|s| s.emphasized && s.syntax_class == "syn-string")
    );
    assert!(spans.iter().any(|s| s.syntax_class == "syn-keyword"));
    assert_eq!(spans.iter().map(text).collect::<String>(), line);
}

#[test]
fn sidebar_resolution_reads_the_same_conflict_without_editor_presentation() {
    let ctx = conflicted_file_txt();
    let path = "file.txt";
    let sides = ctx.get_merge_sides(path).unwrap();
    let resolution = MergeSides::read(&ctx.repo(), path, MergeReadPurpose::Resolution).unwrap();
    assert_eq!(resolution.regions, sides.regions);
    assert_eq!(resolution.revision, sides.revision);
    assert!(resolution.presentation.ours_spans.is_empty());
    assert!(resolution.presentation.theirs_spans.is_empty());
    assert!(resolution.presentation.conflict_partners.is_empty());
}

#[test]
fn indexed_ancestor_shows_only_a_verified_diff3_block() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "start\nancestor\nelsewhere\n")
        .with_commit("base")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "start\nfeature\nelsewhere\n")
        .with_commit("theirs")
        .checkout("main")
        .with_file("file.txt", "start\nmain\nelsewhere\n")
        .with_commit("ours")
        .with_conflict("feature")
        .build();
    let sides = ctx.get_merge_sides("file.txt").unwrap();
    let blob = git2::Oid::from_str(&sides.base_oid.unwrap()).unwrap();
    let selection = MergeBaseSelection {
        ordinal: 0,
        ours: lines("main"),
        theirs: lines("feature"),
    };
    let read = || {
        MergeBaseView::read(
            &ctx.repo(),
            ShownBase {
                file: "file.txt",
                blob,
            },
            Some(&selection),
        )
        .unwrap()
    };
    let file = ctx.repo_path().join("file.txt");
    std::fs::write(
        &file,
        "start\n<<<<<<< HEAD\nmain\n=======\nfeature\n>>>>>>> feature\nelsewhere\n",
    )
    .unwrap();
    assert!(matches!(read(), MergeBaseView::File(text) if text == "start\nancestor\nelsewhere\n"));
    let diff3 = "start\n<<<<<<< HEAD\nmain\n||||||| base\nancestor\n=======\nfeature\n>>>>>>> feature\nelsewhere\n";
    std::fs::write(&file, diff3).unwrap();
    assert!(matches!(read(), MergeBaseView::Conflict(text) if text == "ancestor"));
    std::fs::write(&file, diff3.replace("ancestor", "elsewhere")).unwrap();
    assert!(matches!(read(), MergeBaseView::File(text) if text == "start\nancestor\nelsewhere\n"));
    assert!(ctx.repo().index().unwrap().has_conflicts());
}

#[test]
fn get_merge_sides_reads_the_conflict_git_wrote() {
    let ctx = conflicted_file_txt();

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    assert_eq!(
        sides.regions,
        [MergeRegion::Conflict {
            ours_lines: lines("main content"),
            theirs_lines: lines("feature content"),
        }]
    );
}

#[test]
fn get_merge_sides_reads_a_file_the_user_already_resolved_as_merged() {
    let ctx = conflicted_file_txt();
    std::fs::write(ctx.repo_path().join("file.txt"), "both\n").unwrap();

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    assert_eq!(
        sides.regions,
        [MergeRegion::Merged {
            ours_lines: lines("main content"),
            theirs_lines: lines("feature content"),
            merged_lines: lines("both\n"),
        }]
    );
}

/// A file the user resolved to the current side has no markers and equals that side,
/// as a file git did not merge does, but git did merge it, so it reads as merged.
#[test]
fn get_merge_sides_reads_a_file_the_user_resolved_to_the_current_side_as_merged() {
    let ctx = conflicted_file_txt();
    std::fs::write(ctx.repo_path().join("file.txt"), "main content").unwrap();

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    let sidebar = MergeSides::read(&ctx.repo(), "file.txt", MergeReadPurpose::Resolution);
    assert_eq!(sidebar.unwrap_err().code, Code::NoConflictRegions);
    assert!(ctx.repo().index().unwrap().has_conflicts());

    assert_eq!(
        sides.regions,
        [MergeRegion::Merged {
            ours_lines: lines("main content"),
            theirs_lines: lines("feature content"),
            merged_lines: lines("main content"),
        }]
    );
}

#[test]
fn get_merge_sides_reads_markers_of_the_size_the_attributes_set() {
    let ctx = TestContext::builder()
        .with_file(".gitattributes", "file.txt conflict-marker-size=9\n")
        .with_file("file.txt", "hello\n")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content\n")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content\n=======\n")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();
    std::fs::write(
        ctx.repo_path().join("file.txt"),
        "<<<<<<<<< HEAD\nmain content\n=======\n=========\nfeature content\n>>>>>>>>> feature\n",
    )
    .unwrap();

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    assert_eq!(
        sides.regions[0],
        MergeRegion::Conflict {
            ours_lines: lines("main content\n======="),
            theirs_lines: lines("feature content"),
        }
    );
}

#[test]
fn get_merge_sides_reads_a_conflict_where_both_sides_added_the_file() {
    let ctx = TestContext::builder()
        .with_file("placeholder.txt", "init")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("new_file.txt", "feature version")
        .with_commit("Add new_file on feature")
        .checkout("main")
        .with_file("new_file.txt", "main version")
        .with_commit("Add new_file on main")
        .with_conflict("feature")
        .build();

    let sides = ctx.get_merge_sides("new_file.txt").unwrap();
    assert!(sides.base_oid.is_none());

    assert_eq!(
        sides.regions[0],
        MergeRegion::Conflict {
            ours_lines: lines("main version"),
            theirs_lines: lines("feature version"),
        }
    );
}

/// Git writes markers of its default size when the attribute holds no usable size.
#[test]
fn get_merge_sides_reads_default_markers_when_the_attribute_sets_size_zero() {
    let ctx = TestContext::builder()
        .with_file(".gitattributes", "file.txt conflict-marker-size=0\n")
        .with_file("file.txt", "hello\n")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content\n")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content\n")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();
    std::fs::write(
        ctx.repo_path().join("file.txt"),
        "<<<<<<< HEAD\nmain content\n=======\nfeature content\n>>>>>>> feature\n",
    )
    .unwrap();

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    assert_eq!(
        sides.regions[0],
        MergeRegion::Conflict {
            ours_lines: lines("main content"),
            theirs_lines: lines("feature content"),
        }
    );
}

/// Git does not merge a file marked `-merge`: it leaves the current side in the
/// working tree with no markers. Read as a clean merge, taking the incoming side
/// would silently save the current one.
#[test]
fn get_merge_sides_reads_a_file_git_did_not_merge_as_one_conflict() {
    let ctx = TestContext::builder()
        .with_file(".gitattributes", "file.txt -merge\n")
        .with_file("file.txt", "a\nhello\nz\n")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "a\nfeature content\nz\n")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "a\nmain content\nz\n")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();
    std::fs::write(ctx.repo_path().join("file.txt"), "a\nmain content\nz\n").unwrap();

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    assert_eq!(
        sides.regions,
        [
            MergeRegion::Merged {
                ours_lines: lines("a"),
                theirs_lines: lines("a"),
                merged_lines: lines("a"),
            },
            MergeRegion::Conflict {
                ours_lines: lines("main content"),
                theirs_lines: lines("feature content"),
            },
            MergeRegion::Merged {
                ours_lines: lines("z\n"),
                theirs_lines: lines("z\n"),
                merged_lines: lines("z\n"),
            },
        ]
    );
}
