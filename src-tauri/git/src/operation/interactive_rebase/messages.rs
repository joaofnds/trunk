use super::action::{RebaseAction, RebaseTodoAction};
use crate::commit_id::CommitId;

/// A message belongs to a commit, never to a position in a queue.
///
/// `git rebase -i` opens the editor once per *run* of squashes, at its last item, and not
/// at all for an item it skips as empty.
///
/// In a run the last squash the user edited wins, and a run nobody edited keeps git's
/// combined default. A reword heading a run is not carried into it, since that default is
/// built on the reworded text.
pub(super) fn message_bindings(todo_items: &[RebaseTodoAction]) -> Vec<(CommitId, String)> {
    let mut bindings: Vec<(CommitId, String)> = Vec::new();
    let mut run_last_oid: Option<CommitId> = None;
    let mut run_message: Option<String> = None;

    for item in todo_items.iter().filter(|i| i.action != RebaseAction::Drop) {
        if item.action == RebaseAction::Squash {
            run_last_oid = Some(item.oid);
            if let Some(new_msg) = item.new_message.clone() {
                run_message = Some(new_msg);
            }
            continue;
        }

        if let (Some(oid), Some(message)) = (run_last_oid.take(), run_message.take()) {
            bindings.push((oid, message));
        }

        if item.action == RebaseAction::Reword
            && let Some(new_msg) = item.new_message.clone()
        {
            bindings.push((item.oid, new_msg));
        }
    }

    if let (Some(oid), Some(message)) = (run_last_oid, run_message) {
        bindings.push((oid, message));
    }

    bindings
}

#[cfg(test)]
mod tests;
