mod trees;

use std::path::Path;

use trunk_git::test_repo::leave_out;

use crate::snapshot::index_holds;
use crate::test_context::TestContext;
use crate::working_files;
use trees::{captured_tree, write_tree};

const REGULAR_FILE: i32 = 0o100_644;
#[cfg(unix)]
const SYMLINK: i32 = 0o120_000;
const TREE: i32 = 0o040_000;

#[test]
fn in_memory_capture_matches_file_changes_deletions_and_nested_untracked_paths() {
    let context = TestContext::builder()
        .with_file("changed.txt", "before")
        .with_file("deleted.txt", "delete me")
        .with_commit("base")
        .build();
    context.write("changed.txt", "after");
    std::fs::remove_file(context.repo_path().join("deleted.txt")).unwrap();
    context.write("nested/untracked.txt", "new");
    let repo = context.repo();
    let changed = repo.blob(b"after").unwrap();
    let untracked = repo.blob(b"new").unwrap();
    let nested = write_tree(&repo, &[("untracked.txt", untracked, REGULAR_FILE)]);
    let expected = write_tree(
        &repo,
        &[
            ("changed.txt", changed, REGULAR_FILE),
            ("nested", nested, TREE),
        ],
    );
    drop(repo);

    let captured = captured_tree(&context);

    assert_eq!(captured, expected);
}

#[test]
fn in_memory_capture_observes_a_new_ignore_rule() {
    let context = TestContext::builder()
        .with_file("tracked.txt", "tracked")
        .with_commit("base")
        .build();
    context.write("candidate.txt", "candidate");
    let before_ignore = working_files::write_tree(&context.repo()).unwrap();
    context.write(".git/info/exclude", "candidate.txt\n");
    let repo = context.repo();
    let tracked = repo.blob(b"tracked").unwrap();
    let expected = write_tree(&repo, &[("tracked.txt", tracked, REGULAR_FILE)]);
    drop(repo);

    let after_ignore = captured_tree(&context);

    assert_ne!(after_ignore, before_ignore);
    assert_eq!(after_ignore, expected);
}

#[cfg(unix)]
#[test]
fn in_memory_capture_keeps_the_staged_mode_when_filemode_is_disabled() {
    use std::os::unix::fs::PermissionsExt as _;

    let context = TestContext::builder()
        .with_file("script.sh", "echo hello\n")
        .with_commit("base")
        .build();
    context
        .repo()
        .config()
        .unwrap()
        .set_bool("core.filemode", false)
        .unwrap();
    std::fs::set_permissions(
        context.repo_path().join("script.sh"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let repo = context.repo();
    let script = repo.blob(b"echo hello\n").unwrap();
    let expected = write_tree(&repo, &[("script.sh", script, REGULAR_FILE)]);
    drop(repo);

    let captured = captured_tree(&context);

    assert_eq!(captured, expected);
}

#[cfg(unix)]
#[test]
fn in_memory_capture_matches_a_regular_file_replaced_by_a_symlink() {
    let context = TestContext::builder()
        .with_file("target.txt", "target")
        .with_file("path", "regular")
        .with_commit("base")
        .build();
    std::fs::remove_file(context.repo_path().join("path")).unwrap();
    std::os::unix::fs::symlink("target.txt", context.repo_path().join("path")).unwrap();
    let repo = context.repo();
    let link = repo.blob(b"target.txt").unwrap();
    let target = repo.blob(b"target").unwrap();
    let expected = write_tree(
        &repo,
        &[
            ("path", link, SYMLINK),
            ("target.txt", target, REGULAR_FILE),
        ],
    );
    drop(repo);

    let captured = captured_tree(&context);

    assert_eq!(captured, expected);
}

#[test]
fn in_memory_capture_matches_attribute_driven_crlf_normalization() {
    let context = TestContext::builder()
        .with_file("tracked.txt", "tracked")
        .with_commit("base")
        .build();
    context.write(".gitattributes", "*.txt text eol=lf\n");
    context.write("crlf.txt", b"one\r\ntwo\r\n");
    let repo = context.repo();
    let attributes = repo.blob(b"*.txt text eol=lf\n").unwrap();
    let crlf = repo.blob(b"one\ntwo\n").unwrap();
    let tracked = repo.blob(b"tracked").unwrap();
    let expected = write_tree(
        &repo,
        &[
            (".gitattributes", attributes, REGULAR_FILE),
            ("crlf.txt", crlf, REGULAR_FILE),
            ("tracked.txt", tracked, REGULAR_FILE),
        ],
    );
    drop(repo);

    let captured = captured_tree(&context);

    assert_eq!(captured, expected);
}

#[cfg(unix)]
#[test]
fn index_comparison_observes_a_staged_mode_change_when_filemode_is_disabled() {
    let context = TestContext::builder()
        .with_file("script.sh", "echo hello\n")
        .with_commit("base")
        .build();
    let repo = context.repo();
    repo.config()
        .unwrap()
        .set_bool("core.filemode", false)
        .unwrap();
    let head_tree = repo.head().unwrap().peel_to_tree().unwrap();
    let mut index = repo.index().unwrap();
    let mut entry = index.get_path(Path::new("script.sh"), 0).unwrap();
    entry.mode = 0o100_755;
    index.add(&entry).unwrap();
    index.write().unwrap();

    let holds = index_holds(&repo, &repo.index().unwrap(), &head_tree, None).unwrap();

    assert!(!holds);
}

#[test]
fn index_comparison_refuses_a_conflicted_index() {
    let context = TestContext::builder()
        .with_file("a.txt", "base")
        .with_commit("base")
        .with_branch("topic")
        .with_file("a.txt", "main")
        .with_commit("main")
        .checkout("topic")
        .with_file("a.txt", "topic")
        .with_commit("topic")
        .checkout("main")
        .with_conflict("topic")
        .build();
    let repo = context.repo();
    let tree = repo.head().unwrap().peel_to_tree().unwrap();

    let holds = index_holds(&repo, &repo.index().unwrap(), &tree, None).unwrap();

    assert!(repo.index().unwrap().has_conflicts());
    assert!(!holds);
}

#[test]
fn a_conflicted_file_is_captured_as_the_working_tree_holds_it() {
    let context = TestContext::builder()
        .with_file("a.txt", "base")
        .with_commit("base")
        .with_branch("topic")
        .with_file("a.txt", "main")
        .with_commit("main")
        .checkout("topic")
        .with_file("a.txt", "topic")
        .with_commit("topic")
        .checkout("main")
        .with_conflict("topic")
        .build();
    context.write("a.txt", "half resolved");
    let repo = context.repo();
    let half_resolved = repo.blob(b"half resolved").unwrap();
    let expected = write_tree(&repo, &[("a.txt", half_resolved, REGULAR_FILE)]);
    drop(repo);

    let captured = captured_tree(&context);

    assert_eq!(captured, expected);
}

#[test]
fn a_file_left_out_by_a_sparse_checkout_is_captured_as_staged() {
    let context = TestContext::builder()
        .with_file("a.txt", "kept")
        .with_file("left-out.txt", "left out")
        .with_commit("base")
        .build();
    let repo = context.repo();
    leave_out(&repo, "left-out.txt");
    let head_tree = repo.head().unwrap().peel_to_tree().unwrap().id();

    let captured = captured_tree(&context);

    assert_eq!(captured, head_tree);
}
