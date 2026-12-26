use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::git_process::on_path;
use crate::operation::cherry_pick;
use crate::operation::conflict_stop::{ConflictStop, StoppedOperation};
use crate::operation::sequencer::{Conclusion, Sequencer};
use crate::test_repo::histories::{
    diverged_on_one_file, feature_conflicting_then_writing, on_a_branch_with_no_commit,
};
use crate::test_repo::{TestRepository, git_that_stops, stage};

/// Picking the change of `file.txt` that `feature` made onto `main`, which made another.
pub(super) fn stopped_pick() -> TestRepository {
    let repository = diverged_on_one_file();
    cherry_pick::start(&repository.repo(), repository.id_of("feature"), on_path).unwrap();

    repository
}

pub(super) fn resolve_back_to_head(repository: &TestRepository) {
    stage(&repository.repo(), &[("file.txt", "main content")]);
}

pub(super) fn conclude_pick(
    repository: &TestRepository,
    message: Option<&str>,
) -> Result<Conclusion, TrunkError> {
    Sequencer::CherryPick.conclude(&repository.repo(), message, on_path)
}

/// Stopped on the first of two commits `feature` has over `main`. The second one
/// writes `text` to `file`.
pub(super) fn stopped_before_one_that_writes(file: &str, text: &str) -> TestRepository {
    let repository = feature_conflicting_then_writing(file, text);
    git_that_stops(repository.repo_path(), &["cherry-pick", "main..feature"]);

    repository
}

pub(super) const fn stopped_at(commit: CommitId) -> Conclusion {
    Conclusion::Stopped(ConflictStop {
        operation: StoppedOperation::CherryPick,
        commit,
    })
}

pub(super) fn stopped_with_no_commit_yet() -> TestRepository {
    let (repository, change) = on_a_branch_with_no_commit();
    cherry_pick::start(&repository.repo(), change, on_path).unwrap();

    repository
}

pub(super) fn with_a_file_staged_since() -> TestRepository {
    let repository = stopped_pick();
    Sequencer::CherryPick
        .abort(&repository.repo(), on_path)
        .unwrap();
    stage(&repository.repo(), &[("file.txt", "unrelated")]);

    repository
}
