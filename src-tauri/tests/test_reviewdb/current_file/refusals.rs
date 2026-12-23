use trunk_git::error::Code;
use trunk_review::content_pin::Selection;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::submission::{CurrentFileComment, submit_on_current_file};

use crate::common::context::TestContext;
use crate::fixtures::stored::thread_count;

/// The pin copies the file's bytes into the store, as `pin_block` and as the
/// excerpt the panel and the published document both render. A path the index
/// does not hold as a regular file must never reach that read: a gitignored
/// `.env` and `.git/config` both sit inside the repository root, so the escape
/// guard alone does not refuse them.
#[test]
fn pinning_refuses_a_path_the_index_does_not_hold() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("secret.env"), "TOKEN=abc123").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    for path in ["secret.env", ".git/config"] {
        let err = submit_on_current_file(
            &store,
            &canonical,
            CurrentFileComment {
                file_path: path.to_string(),
                selection: Selection::Lines { start: 1, end: 1 },
                text: "look".to_string(),
                delivery: Delivery::Send,
            },
            1_000,
        )
        .unwrap_err();

        assert_eq!(
            err.code,
            Code::NotFound,
            "{path} is not a tracked file and its bytes must not reach the store",
        );
    }
}

/// A symlink the index tracks points wherever it likes, and the read follows it.
/// The index mode is what tells a regular file from one.
#[test]
fn pinning_refuses_a_tracked_symlink() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("secret.env"), "TOKEN=abc123").unwrap();
    std::os::unix::fs::symlink("secret.env", ctx.repo_path().join("link")).unwrap();
    let repo = git2::Repository::open(ctx.repo_path()).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("link")).unwrap();
    index.write().unwrap();

    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let err = submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "link".to_string(),
            selection: Selection::Lines { start: 1, end: 1 },
            text: "look".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap_err();

    assert_eq!(
        err.code,
        Code::NotFound,
        "a tracked symlink reads whatever it points at, so trackedness alone is not enough",
    );
}

#[test]
fn pinning_refuses_a_regular_index_entry_replaced_by_a_symlink_before_writing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "tracked")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("secret.env"), "DUMMY_SECRET").unwrap();
    std::fs::remove_file(ctx.repo_path().join("a.txt")).unwrap();
    std::os::unix::fs::symlink("secret.env", ctx.repo_path().join("a.txt")).unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let error = submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "a.txt".to_string(),
            selection: Selection::Lines { start: 1, end: 1 },
            text: "look".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert!(!error.message.contains("DUMMY_SECRET"));
    assert_eq!(thread_count(&store, &canonical), 0);
}

#[test]
fn pinning_refuses_a_regular_index_entry_below_a_symlinked_parent_before_writing() {
    let ctx = TestContext::builder()
        .with_file("alias/private", "tracked")
        .with_commit("c1")
        .build();
    std::fs::remove_file(ctx.repo_path().join("alias/private")).unwrap();
    std::fs::remove_dir(ctx.repo_path().join("alias")).unwrap();
    std::fs::write(ctx.repo_path().join(".git/private"), "DUMMY_SECRET").unwrap();
    std::os::unix::fs::symlink(".git", ctx.repo_path().join("alias")).unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let error = submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "alias/private".to_string(),
            selection: Selection::Lines { start: 1, end: 1 },
            text: "look".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert!(!error.message.contains("DUMMY_SECRET"));
    assert_eq!(thread_count(&store, &canonical), 0);
}

#[test]
fn pinning_reports_an_unreadable_index_as_not_found_before_writing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "tracked")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join(".git/index"), "not a git index").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let error = submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "a.txt".to_string(),
            selection: Selection::Lines { start: 1, end: 1 },
            text: "look".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert_eq!(thread_count(&store, &canonical), 0);
}

/// The current-file view refuses a file by git's own rule, a NUL in its first
/// 8000 bytes, so a pin on such a file is a pin on lines nobody could have
/// selected. Line 2 here is plain text, which is what tells this rule from one
/// that only reads the pinned range. The review document renders stored rows
/// only, so a refused pin is also the observed control bytes kept out of it.
#[test]
fn pinning_refuses_a_file_the_current_file_view_calls_binary() {
    let ctx = TestContext::builder()
        .with_binary_file("b.bin", &[0, 1, 2, 3, b'\n', b'A', b'B', b'\n'])
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let error = submit_on_current_file(
        &store,
        &canonical,
        CurrentFileComment {
            file_path: "b.bin".to_string(),
            selection: Selection::Lines { start: 2, end: 2 },
            text: "look".to_string(),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert_eq!(thread_count(&store, &canonical), 0);
}
