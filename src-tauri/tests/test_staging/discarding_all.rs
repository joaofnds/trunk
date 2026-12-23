#[cfg(unix)]
use trunk_git::error::Code;

use crate::common::context::TestContext;
#[cfg(target_os = "macos")]
use crate::fixtures::editor::{open_draft, save_again};
#[cfg(target_os = "macos")]
use crate::fixtures::files::committed;

#[test]
fn discard_all_deletes_nested_untracked_file() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Neutral nested path — see discard_file_deletes_untracked_file_in_subdirectory
    // for why .claude/settings.local.json is unsafe as a fixture name.
    let sub = ctx.repo_path().join("nested/dir");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("untracked.txt"), "{}").unwrap();

    ctx.discard_all().expect("discard_all failed");

    assert!(
        !sub.join("untracked.txt").exists(),
        "expected nested/dir/untracked.txt to be deleted after discard_all"
    );
    assert!(!sub.exists());
}

#[cfg(unix)]
#[test]
fn discard_all_reports_the_untracked_files_it_cannot_delete_and_deletes_the_rest() {
    use std::os::unix::fs::PermissionsExt as _;
    struct Unlock<'a>(&'a std::path::Path);
    impl Drop for Unlock<'_> {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(self.0, std::fs::Permissions::from_mode(0o755));
        }
    }
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let locked = ctx.repo_path().join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::write(locked.join("kept-a.txt"), "kept").unwrap();
    std::fs::write(locked.join("kept-b.txt"), "kept").unwrap();
    // Sorts after locked/, so a discard that stopped at the first failure would leave it.
    let after_locked = ctx.repo_path().join("past-locked.txt");
    std::fs::write(&after_locked, "free").unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    let unlock = Unlock(&locked);

    let result = ctx.discard_all();
    drop(unlock);

    let err = result.expect_err("discard_all reported files it left behind as discarded");
    assert_eq!(err.code, Code::IoError);
    assert!(
        err.message
            .starts_with("Failed to delete locked/kept-a.txt and 1 more:"),
        "{}",
        err.message
    );
    assert!(locked.join("kept-a.txt").exists());
    assert!(locked.join("kept-b.txt").exists());
    assert!(!after_locked.exists());
}

#[cfg(target_os = "macos")]
#[test]
fn discard_all_keeps_an_open_editors_next_save_and_deletes_the_other_files() {
    let ctx = committed("README.md", "hello\n");
    let draft = ctx.repo_path().join("draft.txt");
    let other = ctx.repo_path().join("other.txt");
    std::fs::write(&other, "discard\n").unwrap();
    let editor = open_draft(&draft, "shown\n");

    let result = ctx.discard_all();
    save_again(editor);

    let error = result.unwrap_err();
    assert_eq!(error.code, Code::IoError);
    assert!(error.message.contains("draft.txt"));
    assert_eq!(std::fs::read(draft).unwrap(), b"shown\nlater\n");
    assert!(!other.exists());
}

#[test]
fn discard_all_leaves_an_untracked_repository_nested_in_the_worktree() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let nested = ctx.repo_path().join("nested");
    git2::Repository::init(&nested).unwrap();
    std::fs::write(nested.join("work.txt"), "its own work").unwrap();
    let loose = ctx.repo_path().join("loose.txt");
    std::fs::write(&loose, "loose").unwrap();

    ctx.discard_all()
        .expect("discard_all failed on a nested repository it should leave alone");

    assert!(nested.join(".git").exists());
    assert!(nested.join("work.txt").exists());
    assert!(!loose.exists());
}

#[test]
fn discard_all_restores_staged_versions_and_keeps_them_staged() {
    let ctx = TestContext::builder()
        .with_file("README.md", "committed\n")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("README.md"), "staged\n").unwrap();
    ctx.stage_file("README.md").unwrap();
    std::fs::write(ctx.repo_path().join("README.md"), "staged\nunstaged\n").unwrap();

    ctx.discard_all().expect("discard_all failed");

    let after = std::fs::read_to_string(ctx.repo_path().join("README.md")).unwrap();
    assert_eq!(after, "staged\n");
    assert_eq!(ctx.staged_content("README.md"), "staged\n");
}

#[test]
fn discard_all_leaves_a_conflicted_file_as_it_is() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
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
    std::fs::write(ctx.repo_path().join("file.txt"), "half resolved").unwrap();

    ctx.discard_all().expect("discard_all failed");

    let conflicted = std::fs::read_to_string(ctx.repo_path().join("file.txt")).unwrap();
    assert_eq!(conflicted, "half resolved");
    assert!(ctx.repo().index().unwrap().has_conflicts());
}

#[test]
fn discard_all_leaves_the_changes_made_after_the_user_confirmed() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "a")
        .with_file("b.txt", "b")
        .with_commit("Initial commit")
        .build();
    let root = ctx.repo_path();
    std::fs::write(root.join("a.txt"), "confirmed edit").unwrap();
    std::fs::write(root.join("new.txt"), "confirmed new file").unwrap();
    std::fs::write(root.join("b.txt"), "edit made after the question").unwrap();
    std::fs::write(root.join("late.txt"), "file made after the question").unwrap();

    ctx.discard_all_of(&["a.txt", "new.txt"])
        .expect("discard_all failed");

    assert_eq!(std::fs::read_to_string(root.join("a.txt")).unwrap(), "a");
    assert!(!root.join("new.txt").exists());
    assert_eq!(
        std::fs::read_to_string(root.join("b.txt")).unwrap(),
        "edit made after the question"
    );
    assert!(root.join("late.txt").exists());
}

#[test]
fn discard_all_counts_a_confirmed_change_already_gone_as_discarded() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "a")
        .with_commit("Initial commit")
        .build();

    ctx.discard_all_of(&["a.txt", "gone.txt"])
        .expect("discard_all refused a change that was already gone");
}

#[test]
fn discard_all_reverts_all_changes() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let original = std::fs::read_to_string(ctx.repo_path().join("README.md")).unwrap();

    // Modify tracked file + create untracked file
    std::fs::write(
        ctx.repo_path().join("README.md"),
        "modified for discard_all",
    )
    .unwrap();
    std::fs::write(
        ctx.repo_path().join("brand_new.txt"),
        "untracked for discard_all",
    )
    .unwrap();

    ctx.discard_all().expect("discard_all failed");

    let after = std::fs::read_to_string(ctx.repo_path().join("README.md")).unwrap();
    assert_eq!(
        after, original,
        "expected README.md to revert after discard_all"
    );
    assert!(
        !ctx.repo_path().join("brand_new.txt").exists(),
        "expected brand_new.txt deleted after discard_all"
    );
}
