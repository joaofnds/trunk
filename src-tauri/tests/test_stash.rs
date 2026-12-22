mod common;

use common::context::TestContext;
use trunk_git::error::Code;

// -- stash_save tests --

#[test]
fn stash_save_creates_entry() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Create dirty state: write + stage a file
    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.stash_save("my stash").unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 1);
    assert_eq!(stashes[0].short_name, "stash@{0}");
}

#[test]
fn stash_save_with_empty_message_uses_default() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.stash_save("").unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 1);
    assert!(
        !stashes[0].name.is_empty(),
        "stash name should not be empty"
    );
}

#[test]
fn stash_save_on_clean_workdir_returns_error() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let err = ctx.stash_save("test").unwrap_err();
    assert_eq!(err.code, Code::NothingToStash);
    assert_eq!(err.message, "Nothing to stash. Stage changes first.");
}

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
    let status =
        trunk_lib::commands::staging::get_status_inner(ctx.path(), ctx.state_map()).unwrap();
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
    ctx.assert_stash_content(&oid, "staged.txt", "staged edit\n");
    ctx.assert_stash_content(&oid, "unstaged.txt", "committed unstaged\n");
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

#[test]
fn stash_save_staged_deletion_reverts_file_in_worktree() {
    let ctx = TestContext::builder()
        .with_file("to_delete.txt", "content to delete")
        .with_commit("Initial commit")
        .build();

    // Delete file and stage deletion
    std::fs::remove_file(ctx.repo_path().join("to_delete.txt")).unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index
            .remove_path(std::path::Path::new("to_delete.txt"))
            .unwrap();
        index.write().unwrap();
    }

    ctx.stash_save("stash deletion").unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 1);

    // In worktree: file was restored from HEAD and is clean
    ctx.assert_file_content("to_delete.txt", "content to delete");
    ctx.assert_status_clean();
}

/// The entry is written before the worktree is cleaned, so that a failure here leaves
/// the staged work in the entry as well as the index. The user needs to be told that.
#[cfg(unix)]
#[test]
fn stash_save_reports_the_entry_it_kept_when_the_worktree_cannot_be_cleaned() {
    use std::os::unix::fs::PermissionsExt;

    let ctx = TestContext::builder()
        .with_file("locked/file.txt", "committed\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("locked/file.txt"), "staged\n").unwrap();
    ctx.stage_file("locked/file.txt").unwrap();

    // Removing the file is what the write phase does first, and only the directory's
    // write bit governs that. Clearing it is what makes the write fail.
    let dir = ctx.repo_path().join("locked");
    std::fs::set_permissions(
        ctx.repo_path().join("locked/file.txt"),
        std::fs::Permissions::from_mode(0o400),
    )
    .unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let err = ctx.stash_save("test").unwrap_err();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(err.code, Code::StashIncomplete);
    assert!(
        err.message.contains("still staged"),
        "the message must say the changes are still staged, got '{}'",
        err.message
    );

    let oid = ctx.top_stash_oid();
    ctx.assert_stash_content(&oid, "locked/file.txt", "staged\n");
    ctx.assert_file_content("locked/file.txt", "staged\n");
    ctx.assert_file_staged("locked/file.txt");
}

/// Removing the old path is what keeps the write from following it. A symlink left in
/// place because the remove failed would take the write to whatever it points at, so a
/// failed remove has to stop the stash rather than be discarded.
#[cfg(unix)]
#[test]
fn stash_save_never_writes_through_a_symlink_it_could_not_remove() {
    use std::os::unix::fs::PermissionsExt;

    let ctx = TestContext::builder()
        .with_file("locked/f.txt", "committed\n")
        .with_file("victim.txt", "never staged, never planned\n")
        .with_commit("Initial commit")
        .build();

    // Stage a typechange: the regular file becomes a link pointing outside the plan.
    std::fs::remove_file(ctx.repo_path().join("locked/f.txt")).unwrap();
    std::os::unix::fs::symlink("../victim.txt", ctx.repo_path().join("locked/f.txt")).unwrap();
    ctx.stage_file("locked/f.txt").unwrap();

    let dir = ctx.repo_path().join("locked");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let err = ctx.stash_save("test").unwrap_err();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(err.code, Code::StashIncomplete);
    ctx.assert_file_content("victim.txt", "never staged, never planned\n");
}

/// A staged symlink change is reverted by recreating the link HEAD holds, not by
/// writing its target string into a regular file.
#[cfg(unix)]
#[test]
fn stash_save_restores_the_symlink_head_holds() {
    let ctx = TestContext::builder()
        .with_file("first.txt", "first\n")
        .with_file("second.txt", "second\n")
        .with_commit("Initial commit")
        .build();

    let link = ctx.repo_path().join("link");
    std::os::unix::fs::symlink("first.txt", &link).unwrap();
    ctx.stage_file("link").unwrap();
    ctx.create_commit("add the link", None).unwrap();

    // Retarget it and stage that
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("second.txt", &link).unwrap();
    ctx.stage_file("link").unwrap();

    let oid = {
        ctx.stash_save("retarget").unwrap();
        ctx.top_stash_oid()
    };

    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink(),
        "the restored path must be a symlink, not a file holding the target string"
    );
    assert_eq!(
        std::fs::read_link(&link).unwrap(),
        std::path::Path::new("first.txt")
    );
    ctx.assert_stash_content(&oid, "link", "second.txt");
}

#[cfg(unix)]
#[test]
fn stash_save_restores_a_symlink_whose_target_is_not_utf_8() {
    use std::os::unix::ffi::OsStrExt;

    let target = std::ffi::OsStr::from_bytes(b"caf\xe9.txt");
    let ctx = TestContext::builder()
        .with_file("other.txt", "other\n")
        .with_commit("Initial commit")
        .build();
    let link = ctx.repo_path().join("link");
    std::os::unix::fs::symlink(target, &link).unwrap();
    ctx.stage_file("link").unwrap();
    ctx.create_commit("add the link", None).unwrap();
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("other.txt", &link).unwrap();
    ctx.stage_file("link").unwrap();

    ctx.stash_save("retarget").unwrap();

    assert_eq!(std::fs::read_link(&link).unwrap(), target);
}

#[test]
fn stash_save_conflicted_index_returns_error() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();

    let err = ctx.stash_save("test").unwrap_err();
    assert_eq!(err.code, Code::ConflictedIndex);
    assert_eq!(ctx.list_stashes().unwrap().len(), 0);
}

#[test]
fn stash_save_unborn_branch_returns_error() {
    let ctx = TestContext::new_empty();

    let err = ctx.stash_save("test").unwrap_err();
    assert_eq!(err.code, Code::UnbornBranch);
}

// -- list_stashes tests --

#[test]
fn list_stashes_returns_parent_oid() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.stash_save("stash1").unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert!(stashes[0].parent_oid.is_some());
}

// -- stash_pop tests --

#[test]
fn stash_pop_removes_entry_and_restores_changes() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.stash_save("pop test").unwrap();
    ctx.stash_pop(&ctx.top_stash_oid()).unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 0);
}

// -- stash_apply tests --

#[test]
fn stash_apply_keeps_entry() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.stash_save("apply test").unwrap();
    ctx.stash_apply(&ctx.top_stash_oid()).unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 1, "apply should keep the stash entry");
}

// -- stash_drop tests --

#[test]
fn stash_drop_removes_entry_without_restoring() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("file.txt"), "hello").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.stash_save("drop test").unwrap();
    ctx.stash_drop(&ctx.top_stash_oid()).unwrap();

    let stashes = ctx.list_stashes().unwrap();
    assert_eq!(stashes.len(), 0);
    // file.txt should NOT exist (was stashed, not restored)
    assert!(!ctx.repo_path().join("file.txt").exists());
}

// -- conflicted restore tests --
// Both restore paths deliberately leave the conflicted paths in the worktree and
// keep the stash entry, so the user can resolve without losing the stash.

/// Stash `file.txt`, then commit different content over it, so restoring conflicts.
fn ctx_with_a_conflicting_stash() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("file.txt"), "stashed content").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.stash_save("wip").unwrap();
    std::fs::write(ctx.repo_path().join("file.txt"), "committed content").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.create_commit("Diverging commit", None).unwrap();
    ctx
}

#[test]
fn stash_pop_with_conflicts_reports_conflict_state() {
    let ctx = ctx_with_a_conflicting_stash();

    let err = ctx.stash_pop(&ctx.top_stash_oid()).unwrap_err();

    assert_eq!(err.code, Code::ConflictState);
    assert_eq!(ctx.list_stashes().unwrap().len(), 1);
}

#[test]
fn stash_apply_with_conflicts_reports_conflict_state() {
    let ctx = ctx_with_a_conflicting_stash();

    let err = ctx.stash_apply(&ctx.top_stash_oid()).unwrap_err();

    assert_eq!(err.code, Code::ConflictState);
    assert_eq!(ctx.list_stashes().unwrap().len(), 1);
}

// -- stashes are addressed by identity, not by position --

/// `stash@{n}` is a position in a stack anything can renumber — a second window,
/// a terminal, or this app on another tab. A UI listing captured before the
/// renumbering names one stash and reaches another, and the toast still says
/// success.
mod stash_identity {
    use super::*;

    fn dirty(ctx: &TestContext, name: &str, content: &str) {
        std::fs::write(ctx.repo_path().join(name), content).unwrap();
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new(name)).unwrap();
        index.write().unwrap();
    }

    #[test]
    fn drop_removes_the_stash_the_caller_named_after_a_renumbering() {
        let ctx = TestContext::builder()
            .with_file("README.md", "hello")
            .with_commit("Initial commit")
            .build();

        dirty(&ctx, "target.txt", "target");
        ctx.stash_save("target").unwrap();
        dirty(&ctx, "keep.txt", "keep");
        ctx.stash_save("keep").unwrap();

        // What the UI listed: keep@{0}, target@{1}.
        let listed = ctx.list_stashes().unwrap();
        let target_oid = listed[1].oid.clone();
        assert!(listed[1].name.contains("target"));

        // Another window stashes, and every index shifts by one.
        dirty(&ctx, "newer.txt", "newer");
        ctx.stash_save("newer").unwrap();

        ctx.stash_drop(&target_oid).unwrap();

        let remaining: Vec<String> = ctx
            .list_stashes()
            .unwrap()
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(remaining.len(), 2);
        assert!(
            remaining.iter().any(|n| n.contains("keep")),
            "dropping `target` must leave `keep` alone, got {remaining:?}"
        );
        assert!(
            !remaining.iter().any(|n| n.contains("target")),
            "`target` should be gone, got {remaining:?}"
        );
    }

    #[test]
    fn drop_refuses_a_stash_that_is_already_gone() {
        let ctx = TestContext::builder()
            .with_file("README.md", "hello")
            .with_commit("Initial commit")
            .build();

        dirty(&ctx, "gone.txt", "gone");
        ctx.stash_save("gone").unwrap();
        let oid = ctx.list_stashes().unwrap()[0].oid.clone();
        ctx.stash_drop(&oid).unwrap();

        let err = ctx.stash_drop(&oid).unwrap_err();

        assert_eq!(err.code, Code::StashNotFound);
    }
}

// -- restoring over a staged index --
// `git stash apply` merges into whatever is staged and leaves it staged, so a
// partly staged change never has to be unstaged to bring a stash back.

/// Stash an edit to `file.txt`, then stage a new `other.txt`.
fn ctx_with_a_stash_and_another_file_staged() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("file.txt"), "stashed").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.stash_save("wip").unwrap();
    std::fs::write(ctx.repo_path().join("other.txt"), "staged").unwrap();
    ctx.stage_file("other.txt").unwrap();
    ctx
}

fn staged_paths(ctx: &TestContext) -> Vec<String> {
    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_tree().unwrap();
    let diff = repo.diff_tree_to_index(Some(&head), None, None).unwrap();
    diff.deltas()
        .filter_map(|d| d.new_file().path().map(|p| p.display().to_string()))
        .collect()
}

#[test]
fn stash_apply_over_a_staged_file_restores_the_stash() {
    let ctx = ctx_with_a_stash_and_another_file_staged();

    ctx.stash_apply(&ctx.top_stash_oid()).unwrap();

    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join("file.txt")).unwrap(),
        "stashed"
    );
}

#[test]
fn stash_apply_over_a_staged_file_keeps_it_staged() {
    let ctx = ctx_with_a_stash_and_another_file_staged();

    ctx.stash_apply(&ctx.top_stash_oid()).unwrap();

    assert_eq!(staged_paths(&ctx), vec!["other.txt"]);
}

#[test]
fn stash_pop_over_a_staged_file_restores_and_drops_the_stash() {
    let ctx = ctx_with_a_stash_and_another_file_staged();

    ctx.stash_pop(&ctx.top_stash_oid()).unwrap();

    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join("file.txt")).unwrap(),
        "stashed"
    );
    assert_eq!(ctx.list_stashes().unwrap().len(), 0);
}

#[test]
fn stash_pop_over_a_staged_file_keeps_it_staged() {
    let ctx = ctx_with_a_stash_and_another_file_staged();

    ctx.stash_pop(&ctx.top_stash_oid()).unwrap();

    assert_eq!(staged_paths(&ctx), vec!["other.txt"]);
}

fn staged_content(ctx: &TestContext, path: &str) -> String {
    let repo = ctx.repo();
    let entry = repo
        .index()
        .unwrap()
        .get_path(std::path::Path::new(path), 0)
        .unwrap();
    String::from_utf8(repo.find_blob(entry.id).unwrap().content().to_vec()).unwrap()
}

#[test]
fn stash_apply_over_a_partly_staged_file_keeps_its_staged_content() {
    let ctx = ctx_with_a_stash_and_another_file_staged();
    std::fs::write(ctx.repo_path().join("other.txt"), "edited after staging").unwrap();

    ctx.stash_apply(&ctx.top_stash_oid()).unwrap();

    assert_eq!(staged_content(&ctx, "other.txt"), "staged");
    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join("other.txt")).unwrap(),
        "edited after staging"
    );
}

#[test]
fn stash_apply_over_a_staged_deletion_keeps_it_staged() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_file("gone.txt", "doomed")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("file.txt"), "stashed").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.stash_save("wip").unwrap();
    std::fs::remove_file(ctx.repo_path().join("gone.txt")).unwrap();
    ctx.stage_file("gone.txt").unwrap();

    ctx.stash_apply(&ctx.top_stash_oid()).unwrap();

    assert_eq!(staged_paths(&ctx), vec!["gone.txt"]);
}

mod when_the_stash_changes_a_staged_file {
    use super::*;

    fn ctx_with_the_stashed_file_staged() -> TestContext {
        let ctx = ctx_with_a_stash_and_another_file_staged();
        std::fs::write(ctx.repo_path().join("file.txt"), "staged since").unwrap();
        ctx.stage_file("file.txt").unwrap();
        ctx
    }

    #[test]
    fn apply_refuses_naming_the_file() {
        let ctx = ctx_with_the_stashed_file_staged();

        let err = ctx.stash_apply(&ctx.top_stash_oid()).unwrap_err();

        assert_eq!(err.code, Code::StashOverlapsStaged);
        assert!(err.message.contains("file.txt"), "{}", err.message);
    }

    #[test]
    fn apply_leaves_the_staged_changes_staged() {
        let ctx = ctx_with_the_stashed_file_staged();

        ctx.stash_apply(&ctx.top_stash_oid()).unwrap_err();

        assert_eq!(staged_paths(&ctx), vec!["file.txt", "other.txt"]);
        assert_eq!(staged_content(&ctx, "file.txt"), "staged since");
    }

    /// A stash made with `git stash -u` carries untracked files the app never stashes.
    #[test]
    fn apply_refuses_a_staged_file_the_stash_holds_untracked() {
        let ctx = TestContext::builder()
            .with_file("file.txt", "base")
            .with_commit("Initial commit")
            .build();
        std::fs::write(ctx.repo_path().join("new.txt"), "stashed untracked").unwrap();
        let signature = git2::Signature::now("Test User", "test@example.com").unwrap();
        ctx.repo()
            .stash_save(&signature, "wip", Some(git2::StashFlags::INCLUDE_UNTRACKED))
            .unwrap();
        std::fs::write(ctx.repo_path().join("new.txt"), "staged since").unwrap();
        ctx.stage_file("new.txt").unwrap();

        let err = ctx.stash_apply(&ctx.top_stash_oid()).unwrap_err();

        assert_eq!(err.code, Code::StashOverlapsStaged);
    }

    #[test]
    fn pop_keeps_the_stash() {
        let ctx = ctx_with_the_stashed_file_staged();

        ctx.stash_pop(&ctx.top_stash_oid()).unwrap_err();

        assert_eq!(ctx.list_stashes().unwrap().len(), 1);
    }
}

mod when_the_apply_fails_over_a_staged_file {
    use super::*;

    /// An unstaged edit to the file the stash changes makes libgit2's checkout refuse.
    fn ctx_with_an_unstaged_edit_in_the_way() -> TestContext {
        let ctx = ctx_with_a_stash_and_another_file_staged();
        std::fs::write(ctx.repo_path().join("file.txt"), "unstaged edit").unwrap();
        ctx
    }

    #[test]
    fn apply_leaves_the_staged_changes_staged() {
        let ctx = ctx_with_an_unstaged_edit_in_the_way();

        ctx.stash_apply(&ctx.top_stash_oid()).unwrap_err();

        assert_eq!(staged_paths(&ctx), vec!["other.txt"]);
    }
}

mod when_a_conflict_is_in_progress {
    use super::*;

    /// Stash an edit to `other.txt`, then leave `file.txt` conflicted by restoring a
    /// second stash over a commit that changed it.
    fn ctx_with_a_stash_and_a_conflict() -> TestContext {
        let ctx = ctx_with_a_conflicting_stash();
        std::fs::write(ctx.repo_path().join("other.txt"), "stashed").unwrap();
        ctx.stage_file("other.txt").unwrap();
        ctx.stash_save("other").unwrap();
        let conflicting = ctx.list_stashes().unwrap()[1].oid.clone();
        ctx.stash_apply(&conflicting).unwrap_err();
        ctx
    }

    #[test]
    fn apply_refuses() {
        let ctx = ctx_with_a_stash_and_a_conflict();

        let err = ctx.stash_apply(&ctx.top_stash_oid()).unwrap_err();

        assert_eq!(err.code, Code::UnresolvedConflicts);
    }

    #[test]
    fn apply_leaves_the_conflict_in_place() {
        let ctx = ctx_with_a_stash_and_a_conflict();

        ctx.stash_apply(&ctx.top_stash_oid()).unwrap_err();

        assert!(ctx.repo().index().unwrap().has_conflicts());
    }
}

mod when_an_unstaged_edit_is_in_the_way {
    use super::*;

    /// Stash an edit to `file.txt`, then edit it again without staging.
    fn ctx_with_an_edit_over_the_stashed_file() -> TestContext {
        let ctx = TestContext::builder()
            .with_file("file.txt", "base")
            .with_commit("Initial commit")
            .build();
        std::fs::write(ctx.repo_path().join("file.txt"), "stashed").unwrap();
        ctx.stage_file("file.txt").unwrap();
        ctx.stash_save("wip").unwrap();
        std::fs::write(ctx.repo_path().join("file.txt"), "unstaged edit").unwrap();
        ctx
    }

    #[test]
    fn apply_refuses_naming_the_file() {
        let ctx = ctx_with_an_edit_over_the_stashed_file();

        let err = ctx.stash_apply(&ctx.top_stash_oid()).unwrap_err();

        assert_eq!(err.code, Code::StashOverwritesChanges);
        assert!(err.message.contains("file.txt"), "{}", err.message);
    }

    #[test]
    fn apply_keeps_the_edit() {
        let ctx = ctx_with_an_edit_over_the_stashed_file();

        ctx.stash_apply(&ctx.top_stash_oid()).unwrap_err();

        assert_eq!(
            std::fs::read_to_string(ctx.repo_path().join("file.txt")).unwrap(),
            "unstaged edit"
        );
    }

    #[test]
    fn pop_refuses_and_keeps_the_stash() {
        let ctx = ctx_with_an_edit_over_the_stashed_file();

        let err = ctx.stash_pop(&ctx.top_stash_oid()).unwrap_err();

        assert_eq!(err.code, Code::StashOverwritesChanges);
        assert_eq!(ctx.list_stashes().unwrap().len(), 1);
    }
}

// -- one writer at a time --

mod when_another_writer_runs_meanwhile {
    use super::*;
    use common::drivers::staging::unstage_everything;

    fn committed() -> TestContext {
        TestContext::builder()
            .with_file("README.md", "hello")
            .with_commit("Initial commit")
            .build()
    }

    fn stash_staged(ctx: &TestContext, file_path: &str, message: &str) -> String {
        std::fs::write(ctx.repo_path().join(file_path), file_path).unwrap();
        ctx.stage_file(file_path).unwrap();
        ctx.stash_save(message).unwrap();

        ctx.top_stash_oid()
    }

    /// Another writer stashing `file_path`, staged, with git2's own stash.
    fn stash_with_git2(repo: &mut git2::Repository, file_path: &str) {
        std::fs::write(repo.workdir().unwrap().join(file_path), file_path).unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new(file_path)).unwrap();
        index.write().unwrap();
        let signature = repo.signature().unwrap();
        repo.stash_save(&signature, "saved meanwhile", None)
            .unwrap();
    }

    fn stash_messages(ctx: &TestContext) -> Vec<String> {
        ctx.list_stashes()
            .unwrap()
            .into_iter()
            .map(|stash| stash.name)
            .collect()
    }

    #[test]
    fn stash_save_takes_the_other_writers_file_into_the_stash() {
        let mut ctx = committed();
        std::fs::write(ctx.repo_path().join("stashed.txt"), "stashed").unwrap();
        ctx.stage_file("stashed.txt").unwrap();

        ctx.act_while_another_writer_stages("a.txt", |ctx| ctx.stash_save("wip").map(drop))
            .expect("stash_save failed");

        assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
        ctx.assert_stash_content(&ctx.top_stash_oid(), "a.txt", "a.txt");
    }

    #[test]
    fn stash_apply_keeps_the_other_writers_file() {
        let mut ctx = committed();
        let oid = stash_staged(&ctx, "stashed.txt", "wip");

        ctx.act_while_another_writer_stages("a.txt", |ctx| ctx.stash_apply(&oid).map(drop))
            .expect("stash_apply failed");

        assert_eq!(ctx.paths_staged_over_head(), ["a.txt", "stashed.txt"]);
    }

    #[test]
    fn stash_pop_pops_the_picked_stash_when_another_is_saved_while_it_waits() {
        let mut ctx = committed();
        let picked = stash_staged(&ctx, "picked.txt", "picked");

        ctx.act_while_another_writer(
            |_| (),
            |repo, ()| stash_with_git2(repo, "saved.txt"),
            |ctx| ctx.stash_pop(&picked).map(drop),
        )
        .expect("stash_pop failed");

        ctx.assert_file_content("picked.txt", "picked.txt");
        assert!(
            !ctx.repo_path().join("saved.txt").exists(),
            "the stash saved meanwhile was popped"
        );
        assert_eq!(stash_messages(&ctx), ["On main: saved meanwhile"]);
    }

    #[test]
    fn stash_pop_drops_the_picked_stash_when_another_is_saved_right_after_it_applies() {
        let mut ctx = committed();
        let picked = stash_staged(&ctx, "picked.txt", "picked");

        ctx.act_then_another_writer_at_release(
            |repo| stash_with_git2(repo, "saved.txt"),
            |ctx| ctx.stash_pop(&picked).map(drop),
        )
        .expect("stash_pop failed");

        assert_eq!(stash_messages(&ctx), ["On main: saved meanwhile"]);
    }

    #[test]
    fn stash_apply_leaves_the_index_it_wrote_to_the_next_writer() {
        let mut ctx = committed();
        let oid = stash_staged(&ctx, "stashed.txt", "wip");

        ctx.act_then_another_writer_at_release(
            |repo| unstage_everything(repo),
            |ctx| ctx.stash_apply(&oid).map(drop),
        )
        .expect("stash_apply failed");

        assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
    }
}
