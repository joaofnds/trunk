use std::path::Path;

pub(super) fn branch(repo: &git2::Repository, name: &str) {
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.branch(name, &head, false).unwrap();
}

pub(super) fn checkout(repo: &git2::Repository, name: &str) {
    repo.set_head(&format!("refs/heads/{name}")).unwrap();
    repo.checkout_head(Some(git2::build::CheckoutBuilder::default().force()))
        .unwrap();
}

pub(super) fn conflict(repo: &git2::Repository, branch: &str) {
    let branch_ref = repo.find_branch(branch, git2::BranchType::Local).unwrap();
    let their_commit = branch_ref.get().peel_to_commit().unwrap();
    let annotated = repo.find_annotated_commit(their_commit.id()).unwrap();

    repo.merge(&[&annotated], None, None).unwrap();
}

pub(super) fn tag(repo: &git2::Repository, name: &str) {
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    let object = head.as_object();
    repo.tag_lightweight(name, object, false).unwrap();
}

pub(super) fn remote(repo: &git2::Repository, root: &Path, name: &str) {
    let bare_path = root.join(format!("{name}.git"));
    git2::Repository::init_bare(&bare_path).unwrap();

    let bare_url = bare_path.display().to_string();
    repo.remote(name, &bare_url).unwrap();
}

pub(super) fn tracking(repo: &git2::Repository, remote: &str, branch: &str) {
    let mut config = repo.config().unwrap();
    config
        .set_str(&format!("branch.{branch}.remote"), remote)
        .unwrap();
    config
        .set_str(
            &format!("branch.{branch}.merge"),
            &format!("refs/heads/{branch}"),
        )
        .unwrap();
}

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
