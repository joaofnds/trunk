use super::*;
use std::os::unix::fs::PermissionsExt as _;
use tempfile::TempDir;

fn a_repo_holding(path: &str, contents: &str) -> (TempDir, git2::Repository) {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    let file = dir.path().join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, contents).unwrap();
    (dir, repo)
}

fn a_thread_on(file_path: &str, block: &str, scope: Scope) -> (ThreadId, Target) {
    let pin = ContentPin {
        file_path: file_path.to_string(),
        block: block.to_string(),
        ordinal: 0,
        start_line: 1,
        end_line: 1,
    };

    (ThreadId::from("t1"), Target::CurrentFile { pin, scope })
}

fn a_thread_pinned_to(file_path: &str, block: &str) -> (ThreadId, Target) {
    a_thread_on(file_path, block, Scope::Lines)
}

fn a_thread_about_the_whole_of(file_path: &str, contents: &str) -> (ThreadId, Target) {
    a_thread_on(file_path, contents, Scope::WholeFile)
}

#[test]
fn a_pinned_block_still_in_the_file_resolves() {
    let (_dir, repo) = a_repo_holding("a.txt", "one\ntwo\nthree\n");

    let resolved = resolve_all([a_thread_pinned_to("a.txt", "two")], &repo);

    assert!(
        resolved[0].resolvable,
        "a current-file thread whose block is still there is not an orphan",
    );
}

#[test]
fn a_pinned_block_in_a_nested_file_resolves() {
    let (_dir, repo) = a_repo_holding("nested/a.txt", "one\ntwo\nthree\n");

    let resolved = resolve_all([a_thread_pinned_to("nested/a.txt", "two")], &repo);

    assert!(resolved[0].resolvable);
}

/// Without a working-tree arm this fell to the neither-anchor-nor-commit
/// case and every current-file thread wore a "commit gone" badge.
#[test]
fn a_pinned_block_gone_from_the_file_reports_content_gone() {
    let (_dir, repo) = a_repo_holding("a.txt", "one\nthree\n");

    let resolved = resolve_all([a_thread_pinned_to("a.txt", "two")], &repo);

    assert_eq!(resolved[0].reason, Some(OrphanReason::ContentGone));
}

/// An edit makes a whole-file comment stale, never an orphan: the file it
/// is about is still there to open.
#[test]
fn a_whole_file_pin_on_an_edited_file_resolves() {
    let (_dir, repo) = a_repo_holding("a.txt", "one\nTWO\nthree\n");

    let resolved = resolve_all(
        [a_thread_about_the_whole_of("a.txt", "one\ntwo\nthree\n")],
        &repo,
    );

    assert!(resolved[0].resolvable);
}

#[test]
fn a_whole_file_pin_naming_a_file_that_is_gone_reports_file_gone() {
    let (_dir, repo) = a_repo_holding("a.txt", "one\n");

    let resolved = resolve_all([a_thread_about_the_whole_of("absent.txt", "one\n")], &repo);

    assert_eq!(resolved[0].reason, Some(OrphanReason::FileGone));
}

#[test]
fn a_pin_naming_a_file_that_is_gone_reports_file_gone() {
    let (_dir, repo) = a_repo_holding("a.txt", "one\n");

    let resolved = resolve_all([a_thread_pinned_to("absent.txt", "two")], &repo);

    assert_eq!(resolved[0].reason, Some(OrphanReason::FileGone));
}

/// The current-file view shows a file with a NUL in its first 8000 bytes as
/// binary, with no lines, so a pin into it has no line to resolve to.
#[test]
fn a_pin_in_a_file_that_turned_binary_reports_file_gone() {
    let (_dir, repo) = a_repo_holding("a.txt", "\0\ntwo\n");

    let resolved = resolve_all([a_thread_pinned_to("a.txt", "two")], &repo);

    assert_eq!(resolved[0].reason, Some(OrphanReason::FileGone));
}

#[test]
fn a_pin_in_a_file_that_will_not_read_reports_unreadable() {
    let (dir, repo) = a_repo_holding("a.txt", "one\ntwo\n");
    std::fs::set_permissions(
        dir.path().join("a.txt"),
        std::fs::Permissions::from_mode(0o000),
    )
    .unwrap();

    let resolved = resolve_all([a_thread_pinned_to("a.txt", "two")], &repo);

    assert_eq!(resolved[0].reason, Some(OrphanReason::Unreadable));
}

#[test]
fn a_pin_naming_what_is_now_a_folder_reports_file_gone() {
    let (_dir, repo) = a_repo_holding("a/b.txt", "one\ntwo\n");

    let resolved = resolve_all([a_thread_pinned_to("a", "two")], &repo);

    assert_eq!(resolved[0].reason, Some(OrphanReason::FileGone));
}

#[test]
fn a_pin_naming_a_worktree_symlink_reports_file_gone() {
    let (dir, repo) = a_repo_holding("target.txt", "PINNED_BLOCK\n");
    std::os::unix::fs::symlink("target.txt", dir.path().join("link.txt")).unwrap();

    let resolved = resolve_all([a_thread_pinned_to("link.txt", "PINNED_BLOCK")], &repo);

    assert_eq!(resolved[0].reason, Some(OrphanReason::FileGone));
}

#[test]
fn a_pin_below_a_symlinked_parent_reports_file_gone() {
    let (dir, repo) = a_repo_holding("alias/private", "placeholder");
    std::fs::remove_file(dir.path().join("alias/private")).unwrap();
    std::fs::remove_dir(dir.path().join("alias")).unwrap();
    std::fs::write(dir.path().join(".git/private"), "PINNED_BLOCK\n").unwrap();
    std::os::unix::fs::symlink(".git", dir.path().join("alias")).unwrap();

    let resolved = resolve_all([a_thread_pinned_to("alias/private", "PINNED_BLOCK")], &repo);

    assert_eq!(resolved[0].reason, Some(OrphanReason::FileGone));
}
