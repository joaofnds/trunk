use trunk_git::error::Code;

use crate::common::context::TestContext;

#[test]
fn stash_save_with_unstaged_changes_only_returns_nothing_to_stash_and_preserves_workdir() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("README.md"), "hello edited").unwrap();
    std::fs::write(ctx.repo_path().join("untracked.txt"), "untracked").unwrap();

    let err = ctx.stash_save("test").unwrap_err();
    assert_eq!(err.code, Code::NothingToStash);
    assert_eq!(err.message, "Nothing to stash. Stage changes first.");
    assert_eq!(ctx.list_stashes().unwrap().len(), 0);

    ctx.assert_file_content("README.md", "hello edited");
    ctx.assert_file_unstaged("README.md");
    assert!(ctx.repo_path().join("untracked.txt").exists());
}

#[test]
fn stash_save_takes_only_staged_changes_and_preserves_other_unstaged_files() {
    let ctx = TestContext::builder()
        .with_file("README.md", "initial readme")
        .with_file("unstaged.txt", "initial unstaged")
        .with_commit("Initial commit")
        .build();

    // Stage a change to README.md
    std::fs::write(ctx.repo_path().join("README.md"), "staged readme").unwrap();
    ctx.stage_file("README.md").unwrap();

    // Leave an unstaged change in unstaged.txt
    std::fs::write(
        ctx.repo_path().join("unstaged.txt"),
        "unstaged modification",
    )
    .unwrap();

    ctx.stash_save("staged only").unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 1);

    // Staged change was stashed, so README.md reverts to HEAD content
    ctx.assert_file_content("README.md", "initial readme");

    // Unstaged change in unstaged.txt is preserved in worktree and still unstaged
    ctx.assert_file_content("unstaged.txt", "unstaged modification");
    ctx.assert_file_unstaged("unstaged.txt");

    // Index is clean
    let status = trunk_lib::commands::staging::WorkingTreeStatus::read(&ctx.repo()).unwrap();
    assert!(status.staged.is_empty());
}

#[test]
fn stash_save_entry_holds_the_staged_content_and_not_the_unstaged_one() {
    let ctx = TestContext::builder()
        .with_file("staged.txt", "committed staged\n")
        .with_file("unstaged.txt", "committed unstaged\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("staged.txt"), "staged edit\n").unwrap();
    ctx.stage_file("staged.txt").unwrap();
    std::fs::write(ctx.repo_path().join("unstaged.txt"), "unstaged edit\n").unwrap();

    ctx.stash_save("staged only").unwrap();

    let oid = ctx.top_stash_oid();
    ctx.assert_stash_content(oid, "staged.txt", "staged edit\n");
    ctx.assert_stash_content(oid, "unstaged.txt", "committed unstaged\n");
}

#[test]
fn stash_save_partially_staged_file_non_overlapping_preserves_unstaged_edit() {
    let initial_content =
        "line 1\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\nline 9\nline 10\n";
    let ctx = TestContext::builder()
        .with_file("file.txt", initial_content)
        .with_commit("Initial commit")
        .build();

    // Stage an edit to line 1
    let staged_content =
        "line 1 STAGED\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\nline 9\nline 10\n";
    std::fs::write(ctx.repo_path().join("file.txt"), staged_content).unwrap();
    ctx.stage_file("file.txt").unwrap();

    // Unstaged edit to line 10 in working tree
    let worktree_content = "line 1 STAGED\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\nline 9\nline 10 UNSTAGED\n";
    std::fs::write(ctx.repo_path().join("file.txt"), worktree_content).unwrap();

    ctx.stash_save("partially staged").unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 1);

    // In worktree: line 1 reverted to HEAD ("line 1\n"), while line 10 kept the unstaged edit
    let expected_worktree = "line 1\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\nline 9\nline 10 UNSTAGED\n";
    ctx.assert_file_content("file.txt", expected_worktree);
    ctx.assert_file_unstaged("file.txt");
}

#[cfg(unix)]
#[test]
fn stash_save_keeps_an_unstaged_executable_bit() {
    use std::os::unix::fs::PermissionsExt;

    let ctx = TestContext::builder()
        .with_file("run.sh", "committed\n")
        .with_commit("Initial commit")
        .build();
    let script = ctx.repo_path().join("run.sh");
    std::fs::write(&script, "staged\n").unwrap();
    ctx.stage_file("run.sh").unwrap();
    trunk_git::test_repo::make_executable(&script);

    ctx.stash_save("wip").unwrap();

    ctx.assert_file_content("run.sh", "committed\n");
    assert_ne!(script.metadata().unwrap().permissions().mode() & 0o111, 0);
}

#[test]
fn stash_save_partially_staged_file_overlapping_refuses_with_cannot_separate_changes() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "original content\n")
        .with_commit("Initial commit")
        .build();

    // Stage edit
    std::fs::write(ctx.repo_path().join("file.txt"), "staged edit\n").unwrap();
    ctx.stage_file("file.txt").unwrap();

    // Overlapping unstaged edit
    std::fs::write(ctx.repo_path().join("file.txt"), "unstaged edit\n").unwrap();

    let err = ctx.stash_save("test").unwrap_err();
    assert_eq!(err.code, Code::CannotSeparateChanges);
    assert!(
        err.message
            .contains("Cannot separate staged and unstaged changes in file.txt")
    );
    assert_eq!(ctx.list_stashes().unwrap().len(), 0);

    // Working tree is untouched
    ctx.assert_file_content("file.txt", "unstaged edit\n");
    ctx.assert_file_staged("file.txt");
    ctx.assert_file_unstaged("file.txt");
}

#[test]
fn stash_save_staged_add_further_edited_in_worktree_refuses() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Stage a new file
    std::fs::write(ctx.repo_path().join("new.txt"), "initial new content\n").unwrap();
    ctx.stage_file("new.txt").unwrap();

    // Unstaged edit to the new file
    std::fs::write(ctx.repo_path().join("new.txt"), "diverged new content\n").unwrap();

    let err = ctx.stash_save("test").unwrap_err();
    assert_eq!(err.code, Code::CannotSeparateChanges);
    assert!(
        err.message
            .contains("Cannot separate staged and unstaged changes in new.txt")
    );
    assert_eq!(ctx.list_stashes().unwrap().len(), 0);

    ctx.assert_file_content("new.txt", "diverged new content\n");
}

#[test]
fn stash_save_staged_deletion_with_the_file_recreated_unstaged_refuses() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "committed content\n")
        .with_commit("Initial commit")
        .build();

    // Stage the deletion
    std::fs::remove_file(ctx.repo_path().join("file.txt")).unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.remove_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }

    // The user writes a new file at the same path, unstaged
    std::fs::write(
        ctx.repo_path().join("file.txt"),
        "recreated, never staged\n",
    )
    .unwrap();

    let err = ctx.stash_save("test").unwrap_err();
    assert_eq!(err.code, Code::CannotSeparateChanges);
    assert!(
        err.message
            .contains("Cannot separate staged and unstaged changes in file.txt")
    );
    assert_eq!(ctx.list_stashes().unwrap().len(), 0);

    ctx.assert_file_content("file.txt", "recreated, never staged\n");
}

#[cfg(unix)]
#[test]
fn stash_save_names_a_staged_file_it_cannot_separate_when_its_name_is_not_utf8() {
    let ctx = TestContext::builder()
        .with_file("anchor", "base")
        .with_commit("base")
        .build();
    ctx.stage_only_in_the_index(b"name-\xff", b"raw");

    let err = ctx.stash_save("named").unwrap_err();

    assert_eq!(err.code, Code::CannotSeparateChanges);
    assert!(err.message.contains(r"name-\xff"), "{}", err.message);
}
