use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;

use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::test_repo::git;

use crate::reviewdb::tests::fixtures::anchored_threads::SWEEP_NOW;
use crate::test_review::ReviewRepo;

pub(super) fn repo_with_three_unused_pins() -> (ReviewRepo, [CommitId; 3]) {
    let repo = ReviewRepo::new();
    let unused = [
        repo.snapshot("edit 1", 1_000),
        repo.snapshot("edit 2", 1_001),
        repo.snapshot("edit 3", 1_002),
    ];
    repo.snapshot("current", 1_003);

    (repo, unused)
}

/// Sweep while git's folder is read-only. Deleting a packed ref rewrites
/// packed-refs and needs a lock file in that folder, so every deletion fails.
pub(super) fn sweep_while_locked(repo: &ReviewRepo) -> Result<usize, TrunkError> {
    git(repo.context.repo_path(), &["pack-refs", "--all"]);
    let git_dir = repo.context.repo_path().join(".git");
    let writable = std::fs::metadata(&git_dir).unwrap().permissions();
    std::fs::set_permissions(&git_dir, Permissions::from_mode(0o500)).unwrap();

    let swept = repo.try_sweep(SWEEP_NOW);

    std::fs::set_permissions(&git_dir, writable).unwrap();

    swept
}
