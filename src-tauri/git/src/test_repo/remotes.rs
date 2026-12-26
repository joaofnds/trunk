use git2::Repository;

use super::add_to_config;

/// Gives `repo` a remote libgit2 lists but will not load, since its two sides of what to
/// fetch do not match. Git loads neither.
pub(crate) fn set_a_remote_that_will_not_load(repo: &Repository, name: &str) {
    let fetch = format!("refs/heads/*:refs/remotes/{name}");
    add_to_config(
        repo,
        format!("[remote \"{name}\"]\n\turl = file:///nowhere\n\tfetch = {fetch}\n"),
    );

    assert!(repo.find_remote(name).is_err());
}
