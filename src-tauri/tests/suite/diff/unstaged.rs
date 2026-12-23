use trunk_git::error::Code;

use crate::common::context::TestContext;

#[test]
fn modified_tracked_file_produces_unstaged_hunks() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(
        ctx.repo_path().join("README.md"),
        "modified content for diff",
    )
    .unwrap();

    let file_diffs = ctx
        .diff_unstaged("README.md")
        .expect("diff_unstaged failed");
    assert!(!file_diffs.is_empty(), "expected non-empty file_diffs");

    let fd = &file_diffs[0];
    assert!(!fd.is_binary, "expected is_binary == false");
    assert!(!fd.hunks.is_empty(), "expected non-empty hunks");
}

#[test]
fn an_unstaged_path_with_a_nul_is_refused() {
    let ctx = TestContext::new_empty();

    let result = ctx.diff_unstaged("prefix\0suffix");

    assert_eq!(result.unwrap_err().code, Code::InvalidPath);
}

#[test]
fn clean_file_produces_empty_unstaged_diff() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let file_diffs = ctx
        .diff_unstaged("README.md")
        .expect("diff_unstaged failed");
    assert!(
        file_diffs.is_empty(),
        "expected empty file_diffs for clean file"
    );
}

#[test]
fn untracked_file_shows_content_in_unstaged_diff() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(
        ctx.repo_path().join("new_file.txt"),
        "line1\nline2\nline3\n",
    )
    .unwrap();

    let file_diffs = ctx
        .diff_unstaged("new_file.txt")
        .expect("diff_unstaged failed");
    assert!(
        !file_diffs.is_empty(),
        "expected non-empty file_diffs for untracked file"
    );

    let fd = &file_diffs[0];
    assert_eq!(fd.path, "new_file.txt");
    assert!(
        !fd.hunks.is_empty(),
        "expected hunks with content for untracked file"
    );
    assert!(
        !fd.hunks[0].lines.is_empty(),
        "expected lines in hunk for untracked file"
    );
}

#[test]
fn untracked_file_in_subdirectory_shows_in_unstaged_diff() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::create_dir_all(ctx.repo_path().join("docs")).unwrap();
    std::fs::write(ctx.repo_path().join("docs/notes.md"), "hello\nworld\n").unwrap();

    let file_diffs = ctx
        .diff_unstaged("docs/notes.md")
        .expect("diff_unstaged failed");
    assert!(
        !file_diffs.is_empty(),
        "expected non-empty file_diffs for untracked file in subdir"
    );

    let fd = &file_diffs[0];
    assert_eq!(fd.path, "docs/notes.md");
    assert!(!fd.hunks.is_empty(), "expected hunks with content");
    assert!(!fd.hunks[0].lines.is_empty(), "expected lines in hunk");
}
