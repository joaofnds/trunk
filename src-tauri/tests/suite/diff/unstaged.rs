use trunk_git::error::Code;
use trunk_git::status::Change;
use trunk_git::test_repo::mark_intent_to_add;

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

    let file = ctx.diff_unstaged("README.md").unwrap();

    assert!(!file.is_binary);
    assert_eq!(file.hunks.len(), 1);
}

#[test]
fn an_unstaged_path_with_a_nul_is_refused() {
    let ctx = TestContext::new_empty();

    let result = ctx.diff_unstaged("prefix\0suffix");

    assert_eq!(result.unwrap_err().code, Code::InvalidPath);
}

#[test]
fn a_clean_file_has_no_unstaged_diff() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    assert!(!ctx.has_unstaged_diff("README.md"));
}

#[test]
fn a_file_replaced_by_a_folder_shows_its_own_removal() {
    let ctx = TestContext::builder()
        .with_file("config", "one\n")
        .with_commit("Initial commit")
        .build();
    let config = ctx.repo_path().join("config");
    std::fs::remove_file(&config).unwrap();
    std::fs::create_dir(&config).unwrap();
    std::fs::write(config.join("a"), "a\n").unwrap();

    let file = ctx.diff_unstaged("config").unwrap();

    assert_eq!(
        (file.path.text.as_str(), file.status),
        ("config", Some(Change::Deleted))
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

    let file = ctx.diff_unstaged("new_file.txt").unwrap();

    assert_eq!(file.path.text, "new_file.txt");
    assert_eq!(file.hunks[0].lines.len(), 3);
}

#[test]
fn a_new_file_is_untracked_until_it_is_staged() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("new.txt"), "one\n").unwrap();

    let untracked = ctx.diff_unstaged("new.txt").unwrap();
    ctx.stage_file("new.txt").unwrap();
    let staged = ctx.diff_staged("new.txt").unwrap();

    assert_eq!(
        (untracked.status, untracked.untracked),
        (Some(Change::New), true)
    );
    assert_eq!(
        (staged.status, staged.untracked),
        (Some(Change::New), false)
    );
}

#[test]
fn a_file_marked_intent_to_add_is_a_new_file() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("new.txt"), "one\n").unwrap();
    mark_intent_to_add(&ctx.repo(), "new.txt");

    let file = ctx.diff_unstaged("new.txt").unwrap();

    assert_eq!(file.status, Some(Change::New));
}

#[test]
fn untracked_file_in_subdirectory_shows_in_unstaged_diff() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::create_dir_all(ctx.repo_path().join("docs")).unwrap();
    std::fs::write(ctx.repo_path().join("docs/notes.md"), "hello\nworld\n").unwrap();

    let file = ctx.diff_unstaged("docs/notes.md").unwrap();

    assert_eq!(file.path.text, "docs/notes.md");
    assert_eq!(file.hunks[0].lines.len(), 2);
}
