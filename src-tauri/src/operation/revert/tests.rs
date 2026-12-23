use std::path::PathBuf;

use git2::Repository;
use tempfile::TempDir;

use super::super::test_repo::{commit_file, make_repo};
use super::*;

fn revert_head_path(dir: &TempDir) -> PathBuf {
    dir.path().join(".git").join("REVERT_HEAD")
}

fn head_body(repo: &Repository) -> String {
    repo.head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .message()
        .unwrap()
        .to_string()
}

/// A two-commit linear repo: base then a "v2" change to `f.txt`. Worktree
/// synced to HEAD so subprocess `git revert` sees a clean tree.
fn two_commit_repo() -> (TempDir, Repository, git2::Oid) {
    let (dir, repo) = make_repo();
    let base = commit_file(&repo, "Important change to x", &[], "f.txt", b"base\n");
    let v2 = commit_file(&repo, "change to v2", &[base], "f.txt", b"v2\n");
    repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
        .unwrap();
    (dir, repo, v2)
}

/// A repo where reverting the tip commit conflicts: the tip changes `f.txt`,
/// then a later commit changes `f.txt` again, so reverting the middle commit
/// can't apply cleanly. HEAD's tip is returned as the OID to revert.
fn conflicting_revert_repo() -> (TempDir, Repository, git2::Oid) {
    let (dir, repo) = make_repo();
    let base = commit_file(&repo, "base", &[], "f.txt", b"base\n");
    let mid = commit_file(&repo, "mid change to v2", &[base], "f.txt", b"v2\n");
    // A later commit rewrites the same file so reverting `mid` conflicts.
    commit_file(&repo, "later change to v3", &[mid], "f.txt", b"v3\n");
    repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
        .unwrap();
    (dir, repo, mid)
}

#[test]
fn revert_commit_begin_returns_default_message_with_full_oid() {
    let (dir, repo, oid) = two_commit_repo();
    let message = start(&repo, oid.into()).unwrap();
    let message = message.expect("clean revert must carry a message");
    assert!(
        message.starts_with("Revert \"change to v2\""),
        "got: {message:?}"
    );
    assert!(
        message.contains(&format!("This reverts commit {oid}.")),
        "message must carry the FULL 40-char OID, not a short OID; got: {message:?}"
    );
    assert!(
        revert_head_path(&dir).exists(),
        "begin sets REVERT_HEAD (not committed yet)"
    );
}

#[test]
fn revert_continue_clears_revert_head_and_commits_edited_body() {
    let (dir, repo, oid) = two_commit_repo();
    start(&repo, oid.into()).unwrap();

    let edited = "Revert \"change to v2\"\n\nedited body";
    Sequencer::Revert.conclude(&repo, Some(edited)).unwrap();

    assert!(
        !revert_head_path(&dir).exists(),
        "git commit -m clears REVERT_HEAD"
    );
    let body = head_body(&repo);
    // git appends a trailing newline; the body is otherwise the edited text.
    assert_eq!(
        body.trim_end(),
        edited,
        "HEAD body must equal the edited message"
    );
    assert!(
        !body.lines().any(|l| l.starts_with('#')),
        "no commit body line may start with #; got: {body:?}"
    );
}

#[test]
fn revert_commit_begin_conflict_returns_conflict_state_err() {
    let (_dir, repo, oid) = conflicting_revert_repo();
    let err = start(&repo, oid.into())
        .expect_err("conflicted revert must return Err, never open the editor");
    assert_eq!(err.code, Code::ConflictState);
}

#[test]
fn revert_abort_recovers_clean_tree() {
    let (dir, repo, oid) = two_commit_repo();
    start(&repo, oid.into()).unwrap();
    assert!(
        revert_head_path(&dir).exists(),
        "precondition: begin set REVERT_HEAD"
    );

    Sequencer::Revert.abort(&repo).unwrap();

    assert!(
        !revert_head_path(&dir).exists(),
        "revert --abort clears REVERT_HEAD"
    );
    assert!(
        !trunk_git::status::has_tracked_changes(&repo).unwrap(),
        "revert --abort must leave a clean tree"
    );
}

#[test]
fn revert_continue_strips_conflict_comment_block_from_commit_body() {
    let (_dir, repo, oid) = conflicting_revert_repo();
    // Conflicted begin leaves REVERT_HEAD set; resolve by staging a fix.
    let _ = start(&repo, oid.into());
    trunk_git::test_repo::stage(&repo, &[("f.txt", "resolved\n")]);

    // Finish with a message that carries a trailing `# Conflicts:` block.
    let msg = "Revert \"mid change to v2\"\n\n# Conflicts:\n#\tf.txt";
    Sequencer::Revert.conclude(&repo, Some(msg)).unwrap();

    let body = head_body(&repo);
    assert!(
        !body.lines().any(|l| l.starts_with('#')),
        "--cleanup=strip must remove the # Conflicts: block; got: {body:?}"
    );
}
