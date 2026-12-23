use crate::common::context::TestContext;
use trunk_git::error::TrunkError;
use trunk_git::undo::Undo;
use trunk_lib::commands::commit_actions::UndoResult;
use trunk_lib::commands::commit_actions::{self, Conclusion, ResetMode, RevertBeginResult};

impl TestContext {
    /// Checkout (detach HEAD to) a specific commit by OID
    pub fn checkout_commit(&self, oid: &str) -> Result<(), TrunkError> {
        commit_actions::checkout_commit_inner(self.path(), oid.parse()?, self.state_map())
    }

    /// Create an annotated tag at a specific OID
    pub fn create_tag(&self, oid: &str, tag_name: &str, message: &str) -> Result<(), TrunkError> {
        commit_actions::create_tag_inner(
            self.path(),
            oid.parse()?,
            &tag_name.parse()?,
            message,
            self.state_map(),
        )
    }

    /// Delete a tag by name
    pub fn delete_tag(&self, tag_name: &str) -> Result<(), TrunkError> {
        commit_actions::delete_tag_inner(self.path(), &tag_name.parse()?, self.state_map())
    }

    /// Cherry-pick a commit by OID onto the current branch (shells out to git CLI)
    pub fn cherry_pick(&self, oid: &str) -> Result<(), TrunkError> {
        commit_actions::cherry_pick_inner(self.path(), oid.parse()?, self.state_map())
    }

    /// Finish a conflicted cherry-pick with the given message.
    pub fn cherry_pick_continue(&self, message: &str) -> Result<Conclusion, TrunkError> {
        commit_actions::cherry_pick_continue_inner(self.path(), Some(message), self.state_map())
    }

    /// Continue a conflicted cherry-pick before any message is asked for.
    pub fn cherry_pick_continue_unasked(&self) -> Result<Conclusion, TrunkError> {
        commit_actions::cherry_pick_continue_inner(self.path(), None, self.state_map())
    }

    /// Abort an in-progress cherry-pick, restoring a clean tree.
    pub fn cherry_pick_abort(&self) -> Result<(), TrunkError> {
        commit_actions::cherry_pick_abort_inner(self.path(), self.state_map())
    }

    /// Stage a revert without committing (two-step begin); shells out to git CLI.
    /// Returns the default message read from `MERGE_MSG`.
    pub fn revert_commit_begin(&self, oid: &str) -> Result<RevertBeginResult, TrunkError> {
        commit_actions::revert_commit_begin_inner(self.path(), oid.parse()?, self.state_map())
            .map(|message| RevertBeginResult { message })
    }

    /// Finish a staged revert with the edited message (git commit -m --cleanup=strip).
    pub fn revert_continue(&self, message: &str) -> Result<Conclusion, TrunkError> {
        commit_actions::revert_continue_inner(self.path(), Some(message), self.state_map())
    }

    /// Continue a staged revert before any message is asked for.
    pub fn revert_continue_unasked(&self) -> Result<Conclusion, TrunkError> {
        commit_actions::revert_continue_inner(self.path(), None, self.state_map())
    }

    /// Abort a staged revert (git revert --abort), restoring a clean tree.
    pub fn revert_abort(&self) -> Result<(), TrunkError> {
        commit_actions::revert_abort_inner(self.path(), self.state_map())
    }

    /// Reset HEAD to a commit by OID
    pub fn reset_to_commit(&self, oid: &str, mode: ResetMode) -> Result<(), TrunkError> {
        commit_actions::reset_to_commit_inner(self.path(), oid.parse()?, mode, self.state_map())
    }

    /// Undo the last commit (soft reset HEAD~1) as a user who sees HEAD now and presses Undo,
    /// returning the commit it took back
    pub fn undo_commit(&self) -> Result<UndoResult, TrunkError> {
        let head = self.resolve_ref("HEAD").expect("HEAD did not resolve");
        self.undo_commit_on(&head)
    }

    /// Undo as a user who pressed Undo while HEAD was `expected_head`.
    pub fn undo_commit_on(&self, expected_head: &str) -> Result<UndoResult, TrunkError> {
        commit_actions::undo_commit_inner(self.path(), expected_head.parse()?, self.state_map())
    }

    /// Redo what `undo` took back, in this repository
    pub fn redo_commit(&self, undo: &UndoResult) -> Result<(), TrunkError> {
        commit_actions::redo_commit_inner(
            self.path(),
            &commit_actions::RedoRequest {
                undo: Undo {
                    undone: undo.undone_oid.parse()?,
                    lands_on: undo.head_oid.parse()?,
                },
                expected_path: self.path(),
            },
            self.state_map(),
        )
    }

    /// Check whether the current HEAD commit can be undone
    pub fn check_undo_available(&self) -> Result<bool, TrunkError> {
        commit_actions::check_undo_available_inner(self.path(), self.state_map())
    }
}
