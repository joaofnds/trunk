#[cfg(unix)]
use trunk_git::error::Code;

use crate::common::context::TestContext;
use crate::staging::fixtures::diffs::changed_lines;
use crate::staging::fixtures::files::{committed, joined, numbered_lines, two_rewrites};

/// Commits thirty lines, then inserts a line after line 2 and rewrites line 20,
/// so the second hunk starts one line later on the new side than on the old.
fn shifted_by_an_insertion() -> (TestContext, Vec<String>, Vec<String>) {
    let original = numbered_lines();
    let ctx = TestContext::builder()
        .with_file("shift.txt", &joined(&original))
        .with_commit("Initial commit")
        .build();
    let mut edited = original.clone();
    edited[19] = "line 20 rewritten".to_string();
    edited.insert(2, "inserted".to_string());
    std::fs::write(ctx.repo_path().join("shift.txt"), joined(&edited)).unwrap();
    (ctx, original, edited)
}

/// A file holding the same edit, with the same context, in two places, as repeated
/// boilerplate does, so only where each hunk starts tells the two apart.
fn the_same_edit_twice() -> TestContext {
    let block = ["begin", "one", "two", "three", "four", "five", "end"];
    let mut lines: Vec<String> = (1..=40).map(|n| format!("line {n}")).collect();
    for start in [2, 27] {
        for (offset, text) in block.iter().enumerate() {
            lines[start + offset] = (*text).to_string();
        }
    }
    let ctx = committed("twice.txt", &(lines.join("\n") + "\n"));
    lines[5] = "edit".to_string();
    lines[30] = "edit".to_string();
    std::fs::write(ctx.repo_path().join("twice.txt"), lines.join("\n") + "\n").unwrap();

    ctx
}

#[test]
fn stage_lines_stages_a_hunk_an_earlier_insertion_moved_down() {
    let (ctx, original, _) = shifted_by_an_insertion();
    let unstaged = ctx
        .diff_unstaged("shift.txt")
        .expect("diff_unstaged failed");
    assert_eq!(unstaged[0].hunks.len(), 2, "the edit makes two hunks");

    ctx.stage_lines("shift.txt", 1, &changed_lines(&unstaged, 1))
        .expect("stage_lines failed");

    let mut expected = original;
    expected[19] = "line 20 rewritten".to_string();
    assert_eq!(ctx.staged_content("shift.txt"), joined(&expected));
}

#[test]
fn stage_lines_stages_a_hunk_an_earlier_deletion_moved_up() {
    let original = numbered_lines();
    let ctx = TestContext::builder()
        .with_file("shift.txt", &joined(&original))
        .with_commit("Initial commit")
        .build();
    let mut edited = original.clone();
    edited[19] = "line 20 rewritten".to_string();
    edited.remove(2);
    std::fs::write(ctx.repo_path().join("shift.txt"), joined(&edited)).unwrap();

    let unstaged = ctx
        .diff_unstaged("shift.txt")
        .expect("diff_unstaged failed");
    ctx.stage_lines("shift.txt", 1, &changed_lines(&unstaged, 1))
        .expect("stage_lines failed");

    let mut expected = original;
    expected[19] = "line 20 rewritten".to_string();
    assert_eq!(ctx.staged_content("shift.txt"), joined(&expected));
}

#[test]
fn unstage_lines_unstages_a_hunk_an_earlier_insertion_moved_down() {
    let (ctx, original, _) = shifted_by_an_insertion();
    ctx.stage_file("shift.txt").expect("stage_file failed");
    let staged = ctx.diff_staged("shift.txt").expect("diff_staged failed");

    ctx.unstage_lines("shift.txt", 1, &changed_lines(&staged, 1))
        .expect("unstage_lines failed");

    let mut expected = original;
    expected.insert(2, "inserted".to_string());
    assert_eq!(ctx.staged_content("shift.txt"), joined(&expected));
}

#[test]
fn discard_lines_discards_in_a_hunk_an_earlier_insertion_moved_down() {
    let (ctx, original, _) = shifted_by_an_insertion();
    let unstaged = ctx
        .diff_unstaged("shift.txt")
        .expect("diff_unstaged failed");

    ctx.discard_lines("shift.txt", 1, &changed_lines(&unstaged, 1))
        .expect("discard_lines failed");

    let mut expected = original;
    expected.insert(2, "inserted".to_string());
    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join("shift.txt")).unwrap(),
        joined(&expected)
    );
}

#[test]
fn discard_hunk_discards_the_shown_hunk_after_an_edit_above_it() {
    let (ctx, mut edited) = two_rewrites();
    let shown = ctx.shown_unstaged_hunk("two.txt", 1);
    edited[0] = "line 1 rewritten".to_string();
    std::fs::write(ctx.repo_path().join("two.txt"), joined(&edited)).unwrap();

    ctx.discard_shown_hunk("two.txt", &shown).unwrap();

    let mut expected = edited.clone();
    expected[24] = "line 25".to_string();
    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join("two.txt")).unwrap(),
        joined(&expected)
    );
}

#[test]
fn discard_hunk_refuses_a_shown_hunk_whose_lines_changed() {
    let (ctx, mut edited) = two_rewrites();
    let shown = ctx.shown_unstaged_hunk("two.txt", 1);
    edited[24] = "line 25 rewritten again".to_string();
    std::fs::write(ctx.repo_path().join("two.txt"), joined(&edited)).unwrap();

    let err = ctx.discard_shown_hunk("two.txt", &shown).unwrap_err();

    assert_eq!(err.code, Code::StaleHunk);
    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join("two.txt")).unwrap(),
        joined(&edited)
    );
}

#[test]
fn stage_hunk_stages_the_shown_hunk_after_an_insertion_above_it() {
    let (ctx, mut edited) = two_rewrites();
    let shown = ctx.shown_unstaged_hunk("two.txt", 1);
    edited.insert(0, "inserted".to_string());
    std::fs::write(ctx.repo_path().join("two.txt"), joined(&edited)).unwrap();

    ctx.stage_shown_hunk("two.txt", &shown).unwrap();

    let mut expected = numbered_lines();
    expected[24] = "line 25 rewritten".to_string();
    assert_eq!(ctx.staged_content("two.txt"), joined(&expected));
}

#[test]
fn unstage_hunk_unstages_the_shown_hunk_after_the_index_changed_above_it() {
    let (ctx, mut edited) = two_rewrites();
    ctx.stage_file("two.txt").unwrap();
    let shown = ctx.shown_staged_hunk("two.txt", 1);
    edited[0] = "line 1 rewritten".to_string();
    std::fs::write(ctx.repo_path().join("two.txt"), joined(&edited)).unwrap();
    ctx.stage_file("two.txt").unwrap();

    ctx.unstage_shown_hunk("two.txt", &shown).unwrap();

    let mut expected = edited.clone();
    expected[24] = "line 25".to_string();
    assert_eq!(ctx.staged_content("two.txt"), joined(&expected));
}

#[test]
fn discard_hunk_discards_the_second_of_two_identical_hunks_when_shown_it() {
    let ctx = the_same_edit_twice();
    let shown = ctx.shown_unstaged_hunk("twice.txt", 1);

    ctx.discard_shown_hunk("twice.txt", &shown).unwrap();

    let on_disk = std::fs::read_to_string(ctx.repo_path().join("twice.txt")).unwrap();
    let edited: Vec<usize> = on_disk
        .lines()
        .enumerate()
        .filter(|(_, line)| *line == "edit")
        .map(|(index, _)| index)
        .collect();
    assert_eq!(edited, vec![5], "the first edit stays, the second is gone");
}
