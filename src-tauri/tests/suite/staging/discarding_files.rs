#[cfg(unix)]
use trunk_git::error::Code;

use crate::common::context::TestContext;
#[cfg(target_os = "macos")]
use crate::staging::fixtures::editor::{open_draft, save_again};
use crate::staging::fixtures::files::committed;

#[test]
fn discard_file_reverts_tracked_modification() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let original = std::fs::read_to_string(ctx.repo_path().join("README.md")).unwrap();
    std::fs::write(
        ctx.repo_path().join("README.md"),
        "modified content for discard test",
    )
    .unwrap();

    ctx.discard_file("README.md").expect("discard_file failed");

    let after = std::fs::read_to_string(ctx.repo_path().join("README.md")).unwrap();
    assert_eq!(
        after, original,
        "expected README.md to revert to original content after discard"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn restoring_a_tracked_file_keeps_the_open_editors_next_save() {
    let ctx = committed("draft", "initial\n");
    let path = ctx.repo_path().join("draft");
    let editor = open_draft(&path, "shown\n");

    let result = ctx.discard_file("draft");
    save_again(editor);

    assert_eq!(std::fs::read(&path).unwrap(), b"shown\nlater\n");
    assert_eq!(result.unwrap_err().code, Code::IoError);
}

#[cfg(target_os = "macos")]
#[test]
fn discarding_one_line_keeps_the_open_editors_next_save() {
    let ctx = committed("README.md", "hello\n");
    let path = ctx.repo_path().join("draft");
    let editor = open_draft(&path, "shown\nother\n");

    let result = ctx.discard_lines("draft", 0, &[0]);
    save_again(editor);

    assert_eq!(std::fs::read(&path).unwrap(), b"shown\nother\nlater\n");
    assert_eq!(result.unwrap_err().code, Code::LineApplyFailed);
}

#[test]
fn discard_file_on_a_path_with_no_changes_reports_it_missing() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let err = ctx
        .discard_file("README.md")
        .expect_err("a path with nothing to discard is refused");

    assert_eq!(
        err.code,
        Code::FileNotFound,
        "expected file_not_found error code"
    );
}

#[test]
fn discard_file_restores_the_staged_version_and_keeps_it_staged() {
    let ctx = TestContext::builder()
        .with_file("README.md", "committed\n")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("README.md"), "staged\n").unwrap();
    ctx.stage_file("README.md").unwrap();
    std::fs::write(ctx.repo_path().join("README.md"), "staged\nunstaged\n").unwrap();

    ctx.discard_file("README.md").expect("discard_file failed");

    let after = std::fs::read_to_string(ctx.repo_path().join("README.md")).unwrap();
    assert_eq!(after, "staged\n");
    assert_eq!(ctx.staged_content("README.md"), "staged\n");
}

mod when_git_writes_the_file_with_other_line_endings {
    use super::*;

    fn edited() -> TestContext {
        let ctx = committed("notes", "one\ntwo\n");
        let mut config = ctx.repo().config().unwrap();
        config.set_bool("core.autocrlf", true).unwrap();
        std::fs::write(ctx.repo_path().join("notes"), "one\nedit\n").unwrap();

        ctx
    }

    #[test]
    fn a_discarded_file_is_no_longer_listed() {
        let ctx = edited();

        ctx.discard_file("notes").unwrap();

        ctx.assert_file_content("notes", "one\r\ntwo\r\n");
        ctx.assert_status_clean();
    }

    #[test]
    fn a_file_whose_only_hunk_is_discarded_is_no_longer_listed() {
        let ctx = edited();

        ctx.discard_hunk("notes", 0).unwrap();

        ctx.assert_file_content("notes", "one\r\ntwo\r\n");
        ctx.assert_status_clean();
    }
}

#[test]
fn restoring_a_deleted_file_preserves_the_untracked_directory_now_in_its_place() {
    let ctx = committed("item", "tracked\n");
    let item = ctx.repo_path().join("item");
    std::fs::remove_file(&item).unwrap();
    std::fs::create_dir(&item).unwrap();
    let draft = item.join("draft");
    std::fs::write(&draft, "keep\n").unwrap();

    let result = ctx.discard_file("item");

    assert_eq!(std::fs::read(draft).unwrap(), b"keep\n");
    assert!(result.is_err());
}

#[cfg(unix)]
#[test]
fn restoring_a_tracked_file_never_writes_through_its_replacement_symlink() {
    let ctx = committed("item", "tracked\n");
    git2::Repository::open(ctx.repo_path())
        .unwrap()
        .config()
        .unwrap()
        .set_bool("core.ignorecase", false)
        .unwrap();
    let item = ctx.repo_path().join("item");
    let target = ctx.repo_path().join("other");
    std::fs::write(&target, "keep\n").unwrap();
    std::fs::remove_file(&item).unwrap();
    std::os::unix::fs::symlink(&target, &item).unwrap();

    let result = ctx.discard_file("item");

    assert_eq!(std::fs::read(target).unwrap(), b"keep\n");
    assert_eq!(result.unwrap_err().code, Code::IoError);
    assert!(item.is_symlink());
}

#[test]
fn restoring_a_hard_link_leaves_both_names_untouched() {
    let ctx = committed("item", "tracked\n");
    let item = ctx.repo_path().join("item");
    let alias = ctx.repo_path().join("alias");
    std::fs::write(&item, "changed\n").unwrap();
    std::fs::hard_link(&item, &alias).unwrap();

    let result = ctx.discard_file("item");

    assert_eq!(result.unwrap_err().code, Code::IoError);
    assert_eq!(std::fs::read(item).unwrap(), b"changed\n");
    assert_eq!(std::fs::read(alias).unwrap(), b"changed\n");
}

#[test]
fn restoring_a_deleted_child_preserves_the_untracked_file_now_in_its_parents_place() {
    let ctx = committed("item/child", "tracked\n");
    let item = ctx.repo_path().join("item");
    std::fs::remove_file(item.join("child")).unwrap();
    std::fs::remove_dir(&item).unwrap();
    std::fs::write(&item, "keep\n").unwrap();

    let result = ctx.discard_all_of(&["item/child"]);

    assert_eq!(std::fs::read(item).unwrap(), b"keep\n");
    assert!(result.is_err());
}

#[test]
fn discard_file_deletes_untracked_file() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("brand_new.txt"), "untracked content").unwrap();

    ctx.discard_file("brand_new.txt")
        .expect("discard_file failed");

    assert!(
        !ctx.repo_path().join("brand_new.txt").exists(),
        "expected brand_new.txt to be deleted after discard"
    );
}

#[test]
fn discard_file_deletes_untracked_file_in_subdirectory() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    // Use a neutral nested path: a developer's global gitignore (e.g.
    // ~/.config/git/ignore) may ignore well-known names like
    // .claude/settings.local.json, which would hide the fixture from git
    // status and make this test environment-dependent.
    let sub = ctx.repo_path().join("nested/dir");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("untracked.txt"), "{}").unwrap();

    ctx.discard_file("nested/dir/untracked.txt")
        .expect("discard_file failed for nested untracked file");

    assert!(
        !sub.join("untracked.txt").exists(),
        "expected nested/dir/untracked.txt to be deleted after discard"
    );
    assert!(sub.is_dir());
}

#[cfg(target_os = "macos")]
#[test]
fn discard_file_leaves_an_open_file_until_the_user_retries() {
    let ctx = committed("README.md", "hello\n");
    let path = ctx.repo_path().join("draft.txt");
    std::fs::write(&path, "shown\n").unwrap();
    let reader = std::fs::File::open(&path).unwrap();

    let error = ctx.discard_file("draft.txt").unwrap_err();
    assert_eq!(error.code, Code::IoError);
    assert_eq!(std::fs::read(&path).unwrap(), b"shown\n");

    drop(reader);
    ctx.discard_file("draft.txt").unwrap();
    assert!(!path.exists());
}

#[test]
fn discard_files_throws_away_every_named_change_and_nothing_else() {
    let ctx = TestContext::builder()
        .with_file("dir/edited.txt", "committed\n")
        .with_file("dir/staged.txt", "committed\n")
        .with_file("dir/deleted.txt", "committed\n")
        .with_file("outside.txt", "committed\n")
        .with_commit("Initial commit")
        .build();
    std::fs::remove_file(ctx.repo_path().join("dir/deleted.txt")).unwrap();
    std::fs::write(ctx.repo_path().join("dir/edited.txt"), "edited\n").unwrap();
    std::fs::write(ctx.repo_path().join("dir/staged.txt"), "staged\n").unwrap();
    ctx.stage_file("dir/staged.txt").unwrap();
    std::fs::write(ctx.repo_path().join("dir/staged.txt"), "staged\nunstaged\n").unwrap();
    std::fs::write(ctx.repo_path().join("dir/new.txt"), "untracked\n").unwrap();
    std::fs::write(ctx.repo_path().join("outside.txt"), "edited\n").unwrap();

    ctx.discard_files(&[
        "dir/edited.txt",
        "dir/staged.txt",
        "dir/deleted.txt",
        "dir/new.txt",
    ])
    .expect("discard_files failed");

    let read = |path: &str| std::fs::read_to_string(ctx.repo_path().join(path)).unwrap();
    assert_eq!(read("dir/edited.txt"), "committed\n");
    assert_eq!(read("dir/staged.txt"), "staged\n");
    assert_eq!(ctx.staged_content("dir/staged.txt"), "staged\n");
    assert_eq!(read("dir/deleted.txt"), "committed\n");
    assert!(!ctx.repo_path().join("dir/new.txt").exists());
    assert_eq!(read("outside.txt"), "edited\n");
}

#[test]
fn discard_files_naming_only_untracked_files_restores_no_tracked_file() {
    let ctx = TestContext::builder()
        .with_file("edited.txt", "committed\n")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("edited.txt"), "edited\n").unwrap();
    std::fs::write(ctx.repo_path().join("new.txt"), "untracked\n").unwrap();

    ctx.discard_files(&["new.txt"])
        .expect("discard_files failed");

    let edited = std::fs::read_to_string(ctx.repo_path().join("edited.txt")).unwrap();
    assert_eq!(edited, "edited\n");
    assert!(!ctx.repo_path().join("new.txt").exists());
}

#[test]
fn discard_files_touches_nothing_when_a_named_path_has_no_change() {
    let ctx = TestContext::builder()
        .with_file("edited.txt", "committed\n")
        .with_file("clean.txt", "committed\n")
        .with_commit("Initial commit")
        .build();
    std::fs::write(ctx.repo_path().join("edited.txt"), "edited\n").unwrap();
    std::fs::write(ctx.repo_path().join("new.txt"), "untracked\n").unwrap();

    let err = ctx
        .discard_files(&["edited.txt", "new.txt", "clean.txt"])
        .expect_err("a path with nothing to discard refuses the call");

    assert_eq!(err.code, Code::FileNotFound);
    let edited = std::fs::read_to_string(ctx.repo_path().join("edited.txt")).unwrap();
    assert_eq!(edited, "edited\n");
    assert!(ctx.repo_path().join("new.txt").exists());
}
