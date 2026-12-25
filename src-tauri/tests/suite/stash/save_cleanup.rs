use trunk_git::error::Code;

use crate::common::context::TestContext;

#[test]
fn stash_save_staged_deletion_reverts_file_in_worktree() {
    let ctx = TestContext::builder()
        .with_file("to_delete.txt", "content to delete")
        .with_commit("Initial commit")
        .build();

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

    ctx.assert_file_content("to_delete.txt", "content to delete");
    ctx.assert_status_clean();
}

#[test]
fn stash_save_removes_the_folders_a_staged_new_file_leaves_empty() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .build();
    std::fs::create_dir_all(ctx.repo_path().join("new/deep")).unwrap();
    std::fs::write(ctx.repo_path().join("new/deep/file.txt"), "new").unwrap();
    ctx.stage_file("new/deep/file.txt").unwrap();

    ctx.stash_save("wip").unwrap();

    assert!(!ctx.repo_path().join("new").exists());
}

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
    ctx.assert_stash_content(oid, "locked/file.txt", "staged\n");
    ctx.assert_file_content("locked/file.txt", "staged\n");
    ctx.assert_file_staged("locked/file.txt");
}

#[cfg(unix)]
#[test]
fn stash_save_never_writes_through_a_symlink_it_could_not_remove() {
    use std::os::unix::fs::PermissionsExt;

    let ctx = TestContext::builder()
        .with_file("locked/f.txt", "committed\n")
        .with_file("victim.txt", "never staged, never planned\n")
        .with_commit("Initial commit")
        .build();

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
    ctx.assert_stash_content(oid, "link", "second.txt");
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

#[cfg(unix)]
mod when_a_link_and_a_file_trade_places {
    use std::path::Path;

    use trunk_git::test_repo::replace_with_a_link;

    use crate::common::context::TestContext;

    #[test]
    fn stash_save_restores_the_link_a_staged_file_replaced() {
        let ctx = TestContext::builder()
            .with_file("place", "a file\n")
            .with_commit("Initial commit")
            .build();
        replace_with_a_link(&ctx.repo(), "place", "target");
        ctx.stage_file("place").unwrap();
        ctx.create_commit("make it a link", None).unwrap();
        let place = ctx.repo_path().join("place");
        std::fs::remove_file(&place).unwrap();
        std::fs::write(&place, "a file again\n").unwrap();
        ctx.stage_file("place").unwrap();

        ctx.stash_save("replace the link").unwrap();

        assert_eq!(std::fs::read_link(&place).unwrap(), Path::new("target"));
        ctx.assert_status_clean();
    }

    #[test]
    fn stash_save_restores_the_file_a_staged_link_replaced() {
        let ctx = TestContext::builder()
            .with_file("place", "a file\n")
            .with_commit("Initial commit")
            .build();
        replace_with_a_link(&ctx.repo(), "place", "target");
        ctx.stage_file("place").unwrap();

        ctx.stash_save("replace the file").unwrap();

        ctx.assert_file_content("place", "a file\n");
        ctx.assert_status_clean();
    }
}
