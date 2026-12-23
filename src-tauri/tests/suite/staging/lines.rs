#[cfg(unix)]
use trunk_git::error::Code;

use crate::common::context::TestContext;
use crate::staging::fixtures::diffs::lines_reading;
use crate::staging::fixtures::files::{committed, edited, joined, two_rewrites};

const BEFORE: &str = "one\ntwo\nthree\n";
const AFTER: &str = "one\nTWO\ntwo and a half\nthree\n";

/// `lines.txt` with its second line rewritten and another added below it.
fn rewritten_and_added_to() -> TestContext {
    edited("lines.txt", BEFORE, AFTER)
}

#[test]
fn stage_lines_stages_selected_add_lines() {
    let ctx = rewritten_and_added_to();
    let shown = ctx.diff_unstaged("lines.txt").unwrap();
    let added = lines_reading(&shown, &["+TWO", "+two and a half"]);

    ctx.stage_lines("lines.txt", 0, &added).unwrap();

    assert_eq!(
        ctx.staged_content("lines.txt"),
        "one\ntwo\nTWO\ntwo and a half\nthree\n"
    );
}

#[test]
fn stage_lines_stages_selected_delete_lines() {
    let ctx = rewritten_and_added_to();
    let shown = ctx.diff_unstaged("lines.txt").unwrap();
    let deleted = lines_reading(&shown, &["-two"]);

    ctx.stage_lines("lines.txt", 0, &deleted).unwrap();

    assert_eq!(ctx.staged_content("lines.txt"), "one\nthree\n");
}

#[test]
fn stage_lines_mixed_add_and_delete_selection() {
    let ctx = rewritten_and_added_to();
    let shown = ctx.diff_unstaged("lines.txt").unwrap();
    let rewrite = lines_reading(&shown, &["-two", "+TWO"]);

    ctx.stage_lines("lines.txt", 0, &rewrite).unwrap();

    assert_eq!(ctx.staged_content("lines.txt"), "one\nTWO\nthree\n");
}

#[test]
fn stage_lines_refuses_a_shown_hunk_the_file_no_longer_has() {
    let (ctx, mut edited) = two_rewrites();
    let shown = ctx.shown_unstaged_hunk("two.txt", 1);
    let lines = [3, 4]; // the deletion and addition after three lines of context
    edited[24] = "line 25 rewritten again".to_string();
    std::fs::write(ctx.repo_path().join("two.txt"), joined(&edited)).unwrap();

    let err = ctx
        .stage_shown_lines("two.txt", &shown, &lines)
        .unwrap_err();

    assert_eq!(err.code, Code::StaleHunk);
    assert!(ctx.get_status().unwrap().staged.is_empty());
}

#[test]
fn stage_lines_works_on_untracked_file() {
    let ctx = committed("lines.txt", BEFORE);
    std::fs::write(ctx.repo_path().join("new.txt"), BEFORE).unwrap();
    let shown = ctx.diff_unstaged("new.txt").unwrap();

    ctx.stage_lines("new.txt", 0, &lines_reading(&shown, &["+one"]))
        .unwrap();

    assert_eq!(ctx.staged_content("new.txt"), "one\n");
}

#[test]
fn unstage_lines_unstages_selected_lines() {
    let ctx = rewritten_and_added_to();
    ctx.stage_file("lines.txt").unwrap();
    let shown = ctx.diff_staged("lines.txt").unwrap();
    let added = lines_reading(&shown, &["+two and a half"]);

    ctx.unstage_lines("lines.txt", 0, &added).unwrap();

    assert_eq!(ctx.staged_content("lines.txt"), "one\nTWO\nthree\n");
}

#[test]
fn discard_lines_removes_selected_add_lines_from_file() {
    let ctx = rewritten_and_added_to();
    let shown = ctx.diff_unstaged("lines.txt").unwrap();
    let added = lines_reading(&shown, &["+two and a half"]);

    ctx.discard_lines("lines.txt", 0, &added).unwrap();

    let on_disk = std::fs::read_to_string(ctx.repo_path().join("lines.txt")).unwrap();
    assert_eq!(on_disk, "one\nTWO\nthree\n");
}
