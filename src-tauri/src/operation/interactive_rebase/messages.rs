use std::io;
use std::path::PathBuf;

use trunk_git::commit_id::CommitId;
use trunk_git::editor::MESSAGE_DIR;
use trunk_git::error::{Code, TrunkError};

use super::action::{RebaseAction, RebaseTodoAction};

/// The messages the user edited before the rebase began, each filed under the commit git
/// will name when it opens the editor.
///
/// They live in the repository's git dir rather than the session's scratch directory,
/// because a rebase that stops on a conflict outlives the call that started it and
/// `rebase --continue` still has messages left to deliver.
pub(super) struct EditedMessages(PathBuf);

impl EditedMessages {
    pub(super) fn write(
        repo: &git2::Repository,
        todo_items: &[RebaseTodoAction],
    ) -> Result<Self, TrunkError> {
        let messages = Self(repo.path().join(MESSAGE_DIR));
        // A message left over from an earlier rebase is named for a commit this one could
        // touch without editing.
        messages.clear();

        let bindings = message_bindings(todo_items);
        if !bindings.is_empty() {
            std::fs::create_dir_all(&messages.0).map_err(io_error)?;
        }
        for (oid, message) in bindings {
            std::fs::write(messages.0.join(oid.to_string()), message).map_err(io_error)?;
        }

        Ok(messages)
    }

    pub(super) fn clear(&self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn io_error(error: io::Error) -> TrunkError {
    TrunkError::new(Code::IoError, error.to_string())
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
