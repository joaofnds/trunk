use std::path::Path;

use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::action::{RebaseAction, RebaseTodoAction};

/// Writes the messages the user edited before the rebase began into a new `folder`, each
/// filed under the commit git will name when it opens the editor.
pub(super) fn write(folder: &Path, todo_items: &[RebaseTodoAction]) -> Result<(), TrunkError> {
    std::fs::create_dir(folder)?;
    for (oid, message) in message_bindings(todo_items) {
        std::fs::write(folder.join(oid.to_string()), message)?;
    }

    Ok(())
}

/// Which commit gets which pre-edited message.
///
/// `git rebase -i` opens the editor once per reword, and once per *run* of
/// squashes — at the run's last item, whatever the run's length. It opens it not
/// at all for an item that turns out empty and gets skipped. So a message belongs
/// to a commit, never to a position in a queue.
///
/// Within a run, the winning message is the last squash the user actually edited;
/// a run nobody edited binds nothing and keeps git's combined default. A reword
/// heading a run keeps its own message for its own invocation and does not carry
/// it into the run, whose default is built on the reworded text anyway.
fn message_bindings(todo_items: &[RebaseTodoAction]) -> Vec<(CommitId, String)> {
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
