use std::path::Path;

/// Branch at the current HEAD.
pub(super) fn branch(repo: &git2::Repository, name: &str) {
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.branch(name, &head, false).unwrap();
}

/// Point HEAD at a branch and force the working tree to match.
pub(super) fn checkout(repo: &git2::Repository, name: &str) {
    repo.set_head(&format!("refs/heads/{name}")).unwrap();
    repo.checkout_head(Some(git2::build::CheckoutBuilder::default().force()))
        .unwrap();
}

/// Start a merge and leave the repository in its conflicted state.
pub(super) fn conflict(repo: &git2::Repository, branch: &str) {
    let branch_ref = repo.find_branch(branch, git2::BranchType::Local).unwrap();
    let their_commit = branch_ref.get().peel_to_commit().unwrap();
    let annotated = repo.find_annotated_commit(their_commit.id()).unwrap();

    repo.merge(&[&annotated], None, None).unwrap();
    // Leave the repo in merge/conflict state -- do NOT commit
}

/// Tag the current HEAD.
pub(super) fn tag(repo: &git2::Repository, name: &str) {
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    let obj = head.as_object();
    repo.tag_lightweight(name, obj, false).unwrap();
}

/// Add a bare repository alongside the working one and register it as a remote.
pub(super) fn remote(repo: &git2::Repository, root: &Path, name: &str) {
    // Create a bare repo as the remote
    let bare_path = root.join(format!("{name}.git"));
    git2::Repository::init_bare(&bare_path).unwrap();

    let bare_url = bare_path.display().to_string();
    repo.remote(name, &bare_url).unwrap();
}

/// Configure a branch's upstream.
pub(super) fn tracking(repo: &git2::Repository, remote: &str, branch: &str) {
    let mut cfg = repo.config().unwrap();
    cfg.set_str(&format!("branch.{branch}.remote"), remote)
        .unwrap();
    cfg.set_str(
        &format!("branch.{branch}.merge"),
        &format!("refs/heads/{branch}"),
    )
    .unwrap();
}

/// Push a branch to its remote and seed the tracking ref.
pub(super) fn pushed(repo: &git2::Repository, remote: &str, branch: &str) {
    let mut handle = repo.find_remote(remote).unwrap();
    handle
        .push(&[format!("refs/heads/{branch}:refs/heads/{branch}")], None)
        .unwrap();

    let tip = repo
        .find_reference(&format!("refs/heads/{branch}"))
        .unwrap()
        .peel_to_commit()
        .unwrap();

    // Written here rather than left to the push: over the local transport
    // libgit2 need not update the tip, and without it the branch has no
    // upstream to be ahead of.
    repo.reference(
        &format!("refs/remotes/{remote}/{branch}"),
        tip.id(),
        true,
        "seed the tracking ref",
    )
    .unwrap();
}
