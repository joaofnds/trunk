use git2::StashFlags;

use crate::commit_id::CommitId;
use crate::operation::conflict_stop::{ConflictStop, Outcome, StoppedOperation};
use crate::stash::{Stash, list, save_staged};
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

/// Stages `files` and stashes what is staged.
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

/// The stash and the commit made since each changed `file.txt` its own way.
pub(crate) fn conflicting_with_a_commit() -> (TestRepository, CommitId) {
    let repository = one_commit();
    let stash = stash_staged(&repository, &[("file.txt", "stashed")]);
    commit_files(&repository.repo(), &[("file.txt", Some("committed since"))]);

    (repository, stash)
}

/// The stash changed `file.txt`, and `other.txt` was staged since.
pub(crate) fn with_another_file_staged() -> (TestRepository, CommitId) {
    let repository = one_commit();
    let stash = stash_staged(&repository, &[("file.txt", "stashed")]);
    stage(&repository.repo(), &[("other.txt", "staged")]);

    (repository, stash)
}

/// The stash changed `file.txt`, which has an unstaged edit since.
pub(crate) fn with_an_edit_in_the_way() -> (TestRepository, CommitId) {
    let repository = one_commit();
    let stash = stash_staged(&repository, &[("file.txt", "stashed")]);
    repository.write("file.txt", "unstaged edit");

    (repository, stash)
}

/// The stash changed `file.txt`, which has another change staged since, and so has
/// `other.txt`.
pub(crate) fn with_the_stashed_file_staged() -> (TestRepository, CommitId) {
    let (repository, stash) = with_another_file_staged();
    stage(&repository.repo(), &[("file.txt", "staged since")]);

    (repository, stash)
}
