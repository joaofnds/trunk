use super::histories::linear;
use super::todo_rows::{dropped, picked};
use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::git_process::on_path;
use crate::operation::conflict_stop::{ConflictStop, Outcome, StoppedOperation};
use crate::operation::in_progress::{Operation, OperationKind};
use crate::operation::interactive_rebase::source::read_rebase_source;
use crate::operation::interactive_rebase::{RebaseTodo, RebaseTodoAction, start};
use crate::test_repo::{TestRepository, git_that_stops, stage};

/// Starts the rebase over `base`, or from the root where there is none, with the branch as
/// it is now.
pub(in super::super) fn start_over(
    repository: &TestRepository,
    base: impl Into<Option<CommitId>>,
    items: &[RebaseTodoAction],
) -> Result<Outcome, TrunkError> {
    let repo = repository.repo();
    let (source, _) = read_rebase_source(&repo)?;

    start(&repo, &source, base.into(), items, on_path)
}

/// Starts the rebase `listed` was opened for, with the branch as it was then.
pub(in super::super) fn start_from(
    repository: &TestRepository,
    listed: &RebaseTodo,
    items: &[RebaseTodoAction],
) -> Result<Outcome, TrunkError> {
    start(
        &repository.repo(),
        &listed.source,
        listed.base_oid,
        items,
        on_path,
    )
}

pub(in super::super) const fn stopped_on(commit: CommitId) -> Outcome {
    Outcome::Stopped(ConflictStop {
        operation: StoppedOperation::Rebase,
        commit,
    })
}

pub(in super::super) fn is_stopped(repository: &TestRepository) -> bool {
    OperationKind::under_way(&repository.repo()) == Some(OperationKind::Rebase)
}

pub(in super::super) fn message_shown(repository: &TestRepository) -> Option<String> {
    match Operation::under_way(&repository.repo()) {
        Ok(Some(Operation::Rebase { message, .. })) => message,
        other => panic!("no rebase is stopped: {other:?}"),
    }
}

/// `Base`, `Kept` and `Dropped`, then a commit with `message` that conflicts without the
/// one before it.
pub(in super::super) fn conflicting_once_one_is_dropped(
    message: &str,
) -> (TestRepository, [CommitId; 4]) {
    linear([
        ("shared.txt", "one\n", "Base"),
        ("other.txt", "other\n", "Kept"),
        ("shared.txt", "two\n", "Dropped"),
        ("shared.txt", "three\n", message),
    ])
}

/// Has the rebase stop on the conflict, with `last` for the commit that conflicts.
pub(in super::super) fn rebase_to_the_conflict(
    repository: &TestRepository,
    [base, kept, leaves, conflicts]: [CommitId; 4],
    last: RebaseTodoAction,
) {
    let started = start_over(repository, base, &[picked(kept), dropped(leaves), last]);

    assert_eq!(started, Ok(stopped_on(conflicts)));
}

pub(in super::super) fn rebase_in_a_terminal_to_the_conflict(repository: &TestRepository) {
    repository.set_config(&[("sequence.editor", "sed -i.bak '/Dropped$/s/^pick/drop/'")]);

    git_that_stops(
        repository.repo_path(),
        &["rebase", "--interactive", "HEAD~3"],
    );
}

pub(in super::super) fn resolve_the_conflict(repository: &TestRepository) {
    stage(&repository.repo(), &[("shared.txt", "three\n")]);
}
