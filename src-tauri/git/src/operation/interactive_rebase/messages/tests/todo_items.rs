use crate::commit_id::CommitId;
use crate::operation::interactive_rebase::action::{RebaseAction, RebaseTodoAction};

pub(super) fn commit(digit: char) -> CommitId {
    CommitId::repeating(digit)
}

pub(super) fn item(
    oid: CommitId,
    action: RebaseAction,
    new_message: Option<&str>,
) -> RebaseTodoAction {
    RebaseTodoAction {
        oid,
        action,
        new_message: new_message.map(str::to_string),
    }
}
