use std::path::Path;

use crate::common::context::TestContext;
use crate::remote::fixtures::repo::{git, set_config};

/// Point `branch` at the remote so a bare `git pull`/`git push` has a target.
/// `with_remote` registers the remote but configures no tracking.
pub(crate) fn track_upstream(ctx: &TestContext, remote: &str, branch: &str) {
    set_config(
        ctx,
        &[
            (&format!("branch.{branch}.remote"), remote),
            (
                &format!("branch.{branch}.merge"),
                &format!("refs/heads/{branch}"),
            ),
        ],
    );
}

pub(crate) fn bare_remote(ctx: &TestContext, remote: &str) -> std::path::PathBuf {
    ctx.repo_path().join(format!("{remote}.git"))
}

/// Commit straight into the bare remote, standing in for another clone pushing to it.
pub(crate) fn commit_on_remote(
    bare: &Path,
    branch: &str,
    file: &str,
    content: &str,
    message: &str,
) {
    let repo = git2::Repository::open(bare).unwrap();
    let tip = repo
        .find_reference(&format!("refs/heads/{branch}"))
        .unwrap()
        .peel_to_commit()
        .unwrap();
    let blob = repo.blob(content.as_bytes()).unwrap();
    let mut builder = repo.treebuilder(Some(&tip.tree().unwrap())).unwrap();
    builder
        .insert(file, blob, git2::FileMode::Blob.into())
        .unwrap();
    let tree = repo.find_tree(builder.write().unwrap()).unwrap();
    let sig =
        git2::Signature::new("Test User", "test@example.com", &git2::Time::new(0, 0)).unwrap();
    repo.commit(
        Some(&format!("refs/heads/{branch}")),
        &sig,
        &sig,
        message,
        &tree,
        &[&tip],
    )
    .unwrap();
}

pub(crate) fn branch_on_remote(ctx: &TestContext, branch: &str) {
    git(
        ctx,
        &["push", "origin", &format!("HEAD:refs/heads/{branch}")],
    );
}

pub(crate) fn has_branch(bare: &Path, branch: &str) -> bool {
    git2::Repository::open(bare)
        .unwrap()
        .find_reference(&format!("refs/heads/{branch}"))
        .is_ok()
}

/// Replace `branch`'s tip with a fresh commit on the same parent, as an amend or
/// an interactive rebase would.
pub(crate) fn rewrite_tip(ctx: &TestContext, branch: &str, content: &str) {
    let repo = ctx.repo();
    let tip = repo
        .find_branch(branch, git2::BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap();
    let parent = tip.parent(0).unwrap();
    let blob = repo.blob(content.as_bytes()).unwrap();
    let mut builder = repo.treebuilder(Some(&parent.tree().unwrap())).unwrap();
    builder
        .insert("rewritten.txt", blob, git2::FileMode::Blob.into())
        .unwrap();
    let tree = repo.find_tree(builder.write().unwrap()).unwrap();
    let sig =
        git2::Signature::new("Test User", "test@example.com", &git2::Time::new(0, 0)).unwrap();
    let rewritten = repo
        .commit(
            None,
            &sig,
            &sig,
            &format!("Rewritten {branch}"),
            &tree,
            &[&parent],
        )
        .unwrap();
    repo.reference(
        &format!("refs/heads/{branch}"),
        rewritten,
        true,
        "rewrite tip",
    )
    .unwrap();
    repo.checkout_head(Some(git2::build::CheckoutBuilder::default().force()))
        .unwrap();
}

pub(crate) fn remote_tip(bare: &Path, branch: &str) -> git2::Oid {
    git2::Repository::open(bare)
        .unwrap()
        .find_reference(&format!("refs/heads/{branch}"))
        .unwrap()
        .target()
        .unwrap()
}
