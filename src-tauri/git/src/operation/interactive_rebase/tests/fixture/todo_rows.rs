use crate::commit_id::CommitId;
use crate::operation::interactive_rebase::{RebaseAction, RebaseTodoAction};

pub(in super::super) fn picked(oid: CommitId) -> RebaseTodoAction {
    row(oid, RebaseAction::Pick, None)
}

pub(in super::super) fn dropped(oid: CommitId) -> RebaseTodoAction {
    row(oid, RebaseAction::Drop, None)
}

pub(in super::super) fn reworded(oid: CommitId, message: &str) -> RebaseTodoAction {
    row(oid, RebaseAction::Reword, Some(message))
}

pub(in super::super) fn squashed(oid: CommitId) -> RebaseTodoAction {
    row(oid, RebaseAction::Squash, None)
}

pub(in super::super) fn squashed_as(oid: CommitId, message: &str) -> RebaseTodoAction {
    row(oid, RebaseAction::Squash, Some(message))
}

fn row(oid: CommitId, action: RebaseAction, message: Option<&str>) -> RebaseTodoAction {
    RebaseTodoAction {
        oid,
        action,
        new_message: message.map(str::to_owned),
    }
}
