#[cfg(unix)]
use trunk_git::error::Code;
use trunk_git::status::Change;
use trunk_lib::commands::staging::WorkingTreeStatus;

use crate::common::context::TestContext;
use crate::staging::fixtures::renames::staged_rename_with_one_edit;

#[test]
fn modified_file_shows_in_unstaged_status() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("README.md"), "modified content").unwrap();

    let status = ctx.get_status().expect("get_status failed");
    assert!(
        !status.unstaged.is_empty(),
        "expected unstaged to be non-empty"
    );
    assert!(status.staged.is_empty(), "expected staged to be empty");
}

#[test]
fn get_status_names_a_bare_repository_as_having_no_working_tree() {
    let dir = tempfile::tempdir().unwrap();
    let bare = git2::Repository::init_bare(dir.path()).unwrap();

    let error = WorkingTreeStatus::read(&bare).unwrap_err();

    assert_eq!(error.code, Code::GitBareRepo);
}

#[test]
fn new_file_shows_as_new_in_unstaged() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("brand_new.txt"), "new content").unwrap();

    let status = ctx.get_status().expect("get_status failed");
    let has_new = status
        .unstaged
        .iter()
        .any(|f| matches!(f.status, Change::New));
    assert!(
        has_new,
        "expected at least one entry with status New in unstaged"
    );
}

#[test]
fn modified_tracked_file_shows_as_modified_in_unstaged() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("README.md"), "modified hello").unwrap();

    let status = ctx.get_status().expect("get_status failed");
    let has_modified = status
        .unstaged
        .iter()
        .any(|f| matches!(f.status, Change::Modified));
    assert!(
        has_modified,
        "expected at least one entry with status Modified in unstaged"
    );
}

/// libgit2 marks a staged rename that also changed the file both renamed and modified,
/// and the list names it by its rename.
#[test]
fn the_staging_list_names_a_staged_rename_with_an_edit_renamed() {
    let ctx = staged_rename_with_one_edit();

    let staged = ctx.get_status().unwrap().staged;

    let shown: Vec<(&str, Option<&str>, bool)> = staged
        .iter()
        .map(|file| {
            (
                file.path.as_str(),
                file.old_path.as_deref(),
                matches!(file.status, Change::Renamed),
            )
        })
        .collect();
    assert_eq!(shown, [("math-util.ts", Some("util.ts"), true)]);
}

#[test]
fn a_binary_file_in_conflict_can_take_neither_sides_text() {
    let ctx = TestContext::builder()
        .with_binary_file("image.png", b"\x89PNG\r\n\x1a\n\x00\x00\xff\xfeBASE")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_binary_file("image.png", b"\x89PNG\r\n\x1a\n\x00\x00\xff\xfeTHEM")
        .with_commit("Feature commit")
        .checkout("main")
        .with_binary_file("image.png", b"\x89PNG\r\n\x1a\n\x00\x00\xff\xfeOURS")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();

    let status = ctx.get_status().unwrap();

    let conflicted: Vec<_> = status
        .conflicted
        .iter()
        .map(|file| (file.path.as_str(), file.can_take_sides))
        .collect();
    assert_eq!(conflicted, [("image.png", false)]);
}
