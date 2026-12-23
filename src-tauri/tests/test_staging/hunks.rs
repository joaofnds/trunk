#[cfg(unix)]
use trunk_git::error::Code;

use crate::common::context::TestContext;
use crate::fixtures::files::{joined, two_rewrites};

fn create_multi_hunk_file(ctx: &TestContext) {
    // Original content: 30 lines to ensure context separation between hunks
    let original = (1..=30)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    std::fs::write(ctx.repo_path().join("multi.txt"), &original).unwrap();

    // Stage and commit the original
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("multi.txt")).unwrap();
        index.write().unwrap();
        let tree_oid = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();
        let sig = repo.signature().unwrap();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "Add multi.txt", &tree, &[&head])
            .unwrap();
    }

    // Modify lines near the top AND near the bottom (creates 2 hunks)
    let mut lines: Vec<String> = original
        .split('\n')
        .map(std::string::ToString::to_string)
        .collect();
    lines[1] = "MODIFIED line 2".to_string(); // Near top -> hunk 0
    lines[28] = "MODIFIED line 29".to_string(); // Near bottom -> hunk 1
    std::fs::write(ctx.repo_path().join("multi.txt"), lines.join("\n")).unwrap();
}

#[test]
fn stage_hunk_stages_single_hunk() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    create_multi_hunk_file(&ctx);

    ctx.stage_hunk("multi.txt", 0).expect("stage_hunk failed");

    let staged = ctx.diff_staged("multi.txt").expect("diff_staged failed");
    assert_eq!(staged.len(), 1, "expected 1 file in staged diff");
    assert_eq!(staged[0].hunks.len(), 1, "expected 1 hunk in staged diff");

    let unstaged = ctx
        .diff_unstaged("multi.txt")
        .expect("diff_unstaged failed");
    assert_eq!(unstaged.len(), 1, "expected 1 file in unstaged diff");
    assert_eq!(
        unstaged[0].hunks.len(),
        1,
        "expected 1 hunk remaining in unstaged diff"
    );
}

#[test]
fn stage_hunk_works_on_untracked_file() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Create a brand-new untracked file in a subdirectory
    let subdir = ctx.repo_path().join("subdir");
    std::fs::create_dir_all(&subdir).unwrap();
    std::fs::write(subdir.join("new_file.txt"), "new content\n").unwrap();

    ctx.stage_hunk("subdir/new_file.txt", 0)
        .expect("stage_hunk should work on untracked files in subdirectories");

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        status
            .staged
            .iter()
            .any(|f| f.path == "subdir/new_file.txt"),
        "expected subdir/new_file.txt in staged list"
    );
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
    let ctx = TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("README.md"), "changed\n").unwrap();
    let shown = ctx.shown_unstaged_hunk("README.md", 0);
    std::fs::write(ctx.repo_path().join("README.md"), "hello\n").unwrap();

    let err = ctx.stage_shown_hunk("README.md", &shown).unwrap_err();

    assert_eq!(err.code, Code::StaleHunk);
}

#[test]
fn stage_hunk_refuses_a_file_turned_binary_since_its_diff_was_shown() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("README.md"), "changed\n").unwrap();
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
    let ctx = TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("README.md"), "changed\n").unwrap();
    ctx.stage_file("README.md").unwrap();
    let shown = ctx.shown_staged_hunk("README.md", 0);
    ctx.unstage_file("README.md").unwrap();

    let err = ctx.unstage_shown_hunk("README.md", &shown).unwrap_err();

    assert_eq!(err.code, Code::StaleHunk);
}

#[test]
fn unstage_hunk_unstages_single_hunk() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    create_multi_hunk_file(&ctx);

    // Stage entire file first
    ctx.stage_file("multi.txt").expect("stage_file failed");

    // Unstage hunk 0 only
    ctx.unstage_hunk("multi.txt", 0)
        .expect("unstage_hunk failed");

    let staged = ctx.diff_staged("multi.txt").expect("diff_staged failed");
    assert_eq!(staged.len(), 1, "expected 1 file in staged diff");
    assert_eq!(
        staged[0].hunks.len(),
        1,
        "expected 1 hunk remaining in staged diff"
    );

    let unstaged = ctx
        .diff_unstaged("multi.txt")
        .expect("diff_unstaged failed");
    assert_eq!(unstaged.len(), 1, "expected 1 file in unstaged diff");
    assert_eq!(
        unstaged[0].hunks.len(),
        1,
        "expected 1 hunk in unstaged diff"
    );
}

#[test]
fn discard_hunk_discards_single_hunk() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    create_multi_hunk_file(&ctx);

    ctx.discard_hunk("multi.txt", 0)
        .expect("discard_hunk failed");

    let unstaged = ctx
        .diff_unstaged("multi.txt")
        .expect("diff_unstaged failed");
    assert_eq!(unstaged.len(), 1, "expected 1 file in unstaged diff");
    assert_eq!(
        unstaged[0].hunks.len(),
        1,
        "expected 1 hunk remaining after discard"
    );
}

#[test]
fn discard_hunk_refuses_a_file_left_clean_since_its_diff_was_shown() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("README.md"), "changed\n").unwrap();
    let shown = ctx.shown_unstaged_hunk("README.md", 0);
    std::fs::write(ctx.repo_path().join("README.md"), "hello\n").unwrap();

    let err = ctx.discard_shown_hunk("README.md", &shown).unwrap_err();

    assert_eq!(err.code, Code::StaleHunk);
}
