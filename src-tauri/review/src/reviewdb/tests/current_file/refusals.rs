use trunk_git::error::Code;
use trunk_git::test_repo::{replace_with_a_link, stage_link};

use crate::content_pin::Selection;
use crate::reviewdb::tests::fixtures::links::{
    link_the_folder_into_git, repo_tracking_a_file_in_a_folder,
};
use crate::test_context::TestContext;
use crate::test_review::{ReviewRepo, run_of};

fn first_line() -> Selection {
    Selection::Lines(run_of(1..=1))
}

#[test]
fn an_untracked_file_is_not_found() {
    let repo = ReviewRepo::new();
    repo.ctx.write("secret.env", "TOKEN=abc123");

    let refused = repo
        .comment_on_current_file("secret.env", first_line())
        .unwrap_err();

    assert_eq!(refused.code, Code::NotFound);
}

#[test]
fn a_path_inside_the_git_directory_is_not_found() {
    let repo = ReviewRepo::new();

    let refused = repo
        .comment_on_current_file(".git/config", first_line())
        .unwrap_err();

    assert_eq!(refused.code, Code::NotFound);
}

/// A tracked link reads whatever it points at, so being tracked is not enough.
#[test]
fn a_tracked_symlink_is_not_found() {
    let repo = ReviewRepo::new();
    repo.ctx.write("secret.env", "TOKEN=abc123");
    stage_link(&repo.ctx.repo(), "a.txt", "secret.env");

    let refused = repo
        .comment_on_current_file("a.txt", first_line())
        .unwrap_err();

    assert_eq!(refused.code, Code::NotFound);
}

#[test]
fn a_tracked_file_replaced_by_a_symlink_is_not_found_and_says_nothing_of_its_target() {
    let repo = ReviewRepo::new();
    repo.ctx.write("secret.env", "DUMMY_SECRET");
    replace_with_a_link(&repo.ctx.repo(), "a.txt", "secret.env");

    let refused = repo
        .comment_on_current_file("a.txt", first_line())
        .unwrap_err();

    assert_eq!(refused.code, Code::NotFound);
    assert!(!refused.message.contains("DUMMY_SECRET"));
    assert!(repo.threads().is_empty());
}

#[test]
fn a_tracked_file_below_a_symlinked_parent_is_not_found_and_says_nothing_of_its_target() {
    let repo = repo_tracking_a_file_in_a_folder("tracked");
    link_the_folder_into_git(&repo, "DUMMY_SECRET");

    let refused = repo
        .comment_on_current_file("alias/private", first_line())
        .unwrap_err();

    assert_eq!(refused.code, Code::NotFound);
    assert!(!refused.message.contains("DUMMY_SECRET"));
    assert!(repo.threads().is_empty());
}

#[test]
fn an_index_that_will_not_read_is_reported_and_leaves_no_thread() {
    let repo = ReviewRepo::new();
    repo.ctx.write(".git/index", "not a git index");

    let refused = repo
        .comment_on_current_file("a.txt", first_line())
        .unwrap_err();

    assert_eq!(refused.code, Code::GitError);
    assert!(repo.threads().is_empty());
}

/// The current-file view refuses a file by git's own rule, a NUL in its first
/// 8000 bytes, so a pin on such a file is a pin on lines nobody could have
/// selected. Line 2 here is plain text, which is what tells this rule from one
/// that only reads the pinned range. The review document renders stored rows
/// only, so a refused pin is also the observed control bytes kept out of it.
#[test]
fn a_file_the_current_file_view_calls_binary_is_not_found() {
    let repo = ReviewRepo::over(
        TestContext::builder()
            .with_binary_file("b.bin", &[0, 1, 2, 3, b'\n', b'A', b'B', b'\n'])
            .with_commit("c1")
            .build(),
    );

    let refused = repo
        .comment_on_current_file("b.bin", Selection::Lines(run_of(2..=2)))
        .unwrap_err();

    assert_eq!(refused.code, Code::NotFound);
    assert!(repo.threads().is_empty());
}
