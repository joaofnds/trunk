#[cfg(unix)]
use trunk_git::error::Code;

use crate::common::context::TestContext;
use crate::staging::fixtures::files::{committed, edited, joined, two_rewrites, with_rewritten};

#[test]
fn stage_hunk_stages_single_hunk() {
    let (ctx, _) = two_rewrites();

    ctx.stage_hunk("two.txt", 0).unwrap();

    assert_eq!(ctx.staged_content("two.txt"), with_rewritten(&[10]));
}

#[test]
fn stage_hunk_works_on_untracked_file() {
    let ctx = committed("subdir/tracked.txt", "tracked\n");
    std::fs::write(ctx.repo_path().join("subdir/new.txt"), "new content\n").unwrap();

    ctx.stage_hunk("subdir/new.txt", 0).unwrap();

    assert_eq!(ctx.staged_content("subdir/new.txt"), "new content\n");
}

#[test]
fn stage_hunk_refuses_a_shown_hunk_the_file_no_longer_has() {
    let (ctx, mut edited) = two_rewrites();
    let shown = ctx.shown_unstaged_hunk("two.txt", 1);
    edited[24] = "line 25 rewritten again".to_string();
    std::fs::write(ctx.repo_path().join("two.txt"), joined(&edited)).unwrap();

    let err = ctx.stage_shown_hunk("two.txt", &shown).unwrap_err();

    assert_eq!(err.code, Code::StaleHunk);
    assert!(ctx.get_status().unwrap().staged.is_empty());
}

#[test]
fn stage_hunk_refuses_a_file_left_clean_since_its_diff_was_shown() {
    let ctx = edited("README.md", "hello\n", "changed\n");
    let shown = ctx.shown_unstaged_hunk("README.md", 0);
    std::fs::write(ctx.repo_path().join("README.md"), "hello\n").unwrap();

    let err = ctx.stage_shown_hunk("README.md", &shown).unwrap_err();

    assert_eq!(err.code, Code::StaleHunk);
}

#[test]
fn stage_hunk_refuses_a_file_turned_binary_since_its_diff_was_shown() {
    let ctx = edited("README.md", "hello\n", "changed\n");
    let shown = ctx.shown_unstaged_hunk("README.md", 0);
    std::fs::write(ctx.repo_path().join("README.md"), b"changed\0binary\n").unwrap();

    let err = ctx.stage_shown_hunk("README.md", &shown).unwrap_err();

    assert_eq!(err.code, Code::StaleHunk);
}

#[test]
fn stage_hunk_stages_a_file_the_terminal_marked_intent_to_add() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("new.txt"), "one\ntwo\n").unwrap();
    let marked = std::process::Command::new("git")
        .args(["add", "--intent-to-add", "new.txt"])
        .current_dir(ctx.repo_path())
        .status()
        .unwrap();
    assert!(marked.success());
    let shown = ctx.shown_unstaged_hunk("new.txt", 0);

    ctx.stage_shown_hunk("new.txt", &shown).unwrap();

    assert_eq!(ctx.staged_content("new.txt"), "one\ntwo\n");
}

#[test]
fn unstage_hunk_refuses_a_file_left_unstaged_since_its_diff_was_shown() {
    let ctx = edited("README.md", "hello\n", "changed\n");
    ctx.stage_file("README.md").unwrap();
    let shown = ctx.shown_staged_hunk("README.md", 0);
    ctx.unstage_file("README.md").unwrap();

    let err = ctx.unstage_shown_hunk("README.md", &shown).unwrap_err();

    assert_eq!(err.code, Code::StaleHunk);
}

#[test]
fn unstage_hunk_unstages_single_hunk() {
    let (ctx, _) = two_rewrites();
    ctx.stage_file("two.txt").unwrap();

    ctx.unstage_hunk("two.txt", 0).unwrap();

    assert_eq!(ctx.staged_content("two.txt"), with_rewritten(&[25]));
}

#[test]
fn discard_hunk_discards_single_hunk() {
    let (ctx, _) = two_rewrites();

    ctx.discard_hunk("two.txt", 0).unwrap();

    let on_disk = std::fs::read_to_string(ctx.repo_path().join("two.txt")).unwrap();
    assert_eq!(on_disk, with_rewritten(&[25]));
}

#[test]
fn discard_hunk_refuses_a_file_left_clean_since_its_diff_was_shown() {
    let ctx = edited("README.md", "hello\n", "changed\n");
    let shown = ctx.shown_unstaged_hunk("README.md", 0);
    std::fs::write(ctx.repo_path().join("README.md"), "hello\n").unwrap();

    let err = ctx.discard_shown_hunk("README.md", &shown).unwrap_err();

    assert_eq!(err.code, Code::StaleHunk);
}
// 1
// 2
