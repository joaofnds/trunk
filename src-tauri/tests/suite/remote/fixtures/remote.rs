use std::path::Path;

use trunk_git::test_repo::{by, commit_beside, git};

use crate::common::context::TestContext;

pub(crate) fn track_upstream(context: &TestContext, remote: &str, branch: &str) {
    context.set_config(&[
        (&format!("branch.{branch}.remote"), remote),
        (
            &format!("branch.{branch}.merge"),
            &format!("refs/heads/{branch}"),
        ),
    ]);
}

pub(crate) fn bare_remote(context: &TestContext, remote: &str) -> std::path::PathBuf {
    context.repo_path().join(format!("{remote}.git"))
}

pub(crate) fn commit_on_remote(
    bare: &Path,
    branch: &str,
    file: &str,
    content: &str,
    message: &str,
) {
    commit_files_on_remote(bare, branch, &[(file, Some(content))], message);
}

pub(crate) fn commit_files_on_remote(
    bare: &Path,
    branch: &str,
    files: &[(&str, Option<&str>)],
    message: &str,
) {
    let repo = git2::Repository::open(bare).unwrap();
    let name = format!("refs/heads/{branch}");
    let tip = repo.refname_to_id(&name).unwrap();

    let commit = commit_beside(&repo, &[tip], files, &by("Leo", 0), message);
    repo.reference(&name, commit, true, "push").unwrap();
}

pub(crate) fn branch_on_remote(context: &TestContext, branch: &str) {
    git(
        context.repo_path(),
        &["push", "origin", &format!("HEAD:refs/heads/{branch}")],
    );
}

pub(crate) fn has_branch(bare: &Path, branch: &str) -> bool {
    git2::Repository::open(bare)
        .unwrap()
        .find_reference(&format!("refs/heads/{branch}"))
        .is_ok()
}

pub(crate) fn rewrite_tip(context: &TestContext, branch: &str, text: &str) {
    let repo = context.repo();
    let name = format!("refs/heads/{branch}");
    let tip = repo.refname_to_id(&name).unwrap();
    let parent = repo.find_commit(tip).unwrap().parent_id(0).unwrap();

    let rewritten = commit_beside(
        &repo,
        &[parent],
        &[("rewritten.txt", Some(text))],
        &by("Mia", 0),
        &format!("Rewritten {branch}"),
    );
    repo.reference(&name, rewritten, true, "rewrite tip")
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
