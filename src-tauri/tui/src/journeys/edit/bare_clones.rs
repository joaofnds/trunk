use tempfile::TempDir;
use trunk_git::test_repo::fixture;

use crate::fixture::commit_files;

/// `config` is the name of a file every git directory holds.
pub(super) fn bare_clone_committing_a_file_named_config() -> TempDir {
    let (origin, repo) = fixture();
    commit_files(&repo, &[("config", Some("committed\n"))], "add config");
    let bare = TempDir::new().unwrap();
    git2::build::RepoBuilder::new()
        .bare(true)
        .clone(origin.path().to_str().unwrap(), bare.path())
        .unwrap();

    bare
}
