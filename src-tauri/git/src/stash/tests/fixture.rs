use git2::StashFlags;

use crate::commit_id::CommitId;
use crate::operation::conflict_stop::{ConflictStop, Outcome, StoppedOperation};
use crate::stash::{Stash, list, save_staged};
#[cfg(unix)]
use crate::test_repo::git;
use crate::test_repo::histories::one_commit;
use crate::test_repo::{TestRepository, by, commit_files, stage};

pub(crate) fn stashes(repository: &TestRepository) -> Vec<Stash> {
    list(&mut repository.repo()).unwrap()
}

pub(crate) const fn stopped_on(stash: CommitId) -> Outcome {
    Outcome::Stopped(ConflictStop {
        operation: StoppedOperation::Stash,
        commit: stash,
    })
}

pub(crate) fn newest(repository: &TestRepository) -> CommitId {
    stashes(repository)[0].oid
}

pub(crate) fn stash_staged(repository: &TestRepository, files: &[(&str, &str)]) -> CommitId {
    let repo = repository.repo();
    stage(&repo, files);
    save_staged(&repo, "wip").unwrap();

    newest(repository)
}

/// As `git stash -u`, which the app never runs.
pub(crate) fn stash_with_untracked_files(repository: &TestRepository) -> CommitId {
    let flags = Some(StashFlags::INCLUDE_UNTRACKED);

    repository
        .repo()
        .stash_save(&by("Mia", 100), "wip", flags)
        .unwrap()
        .into()
}

#[cfg(unix)]
pub(crate) fn stashed_by_git(settings: &[&str], message: &[u8]) -> TestRepository {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt as _;

    let repository = one_commit();
    repository.write("file.txt", "stashed");
    let settings = settings.iter().flat_map(|setting| ["-c", setting]);
    let push = ["stash", "push", "--quiet", "--message"];
    let arguments: Vec<&OsStr> = settings
        .chain(push)
        .map(OsStr::new)
        .chain([OsStr::from_bytes(message)])
        .collect();

    git(repository.repo_path(), &arguments);

    repository
}

pub(crate) fn conflicting_with_a_commit() -> (TestRepository, CommitId) {
    let repository = one_commit();
    let stash = stash_staged(&repository, &[("file.txt", "stashed")]);
    commit_files(&repository.repo(), &[("file.txt", Some("committed since"))]);

    (repository, stash)
}

pub(crate) fn with_another_file_staged() -> (TestRepository, CommitId) {
    let repository = one_commit();
    let stash = stash_staged(&repository, &[("file.txt", "stashed")]);
    stage(&repository.repo(), &[("other.txt", "staged")]);

    (repository, stash)
}

pub(crate) fn with_an_edit_in_the_way() -> (TestRepository, CommitId) {
    let repository = one_commit();
    let stash = stash_staged(&repository, &[("file.txt", "stashed")]);
    repository.write("file.txt", "unstaged edit");

    (repository, stash)
}

pub(crate) fn with_the_stashed_file_staged() -> (TestRepository, CommitId) {
    let (repository, stash) = with_another_file_staged();
    stage(&repository.repo(), &[("file.txt", "staged since")]);

    (repository, stash)
}
