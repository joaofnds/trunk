use crate::common::context::TestContext;
use trunk_git::error::TrunkError;
use trunk_git::tag;
use trunk_git::undo::{self, Undo};
use trunk_lib::operation::reset::{ResetMode, reset};
use trunk_lib::operation::undo::{redo, undo};
use trunk_lib::operation::{Conclusion, Sequencer, cherry_pick, revert};

impl TestContext {
    /// Checkout (detach HEAD to) a specific commit by OID
    pub(crate) fn checkout_commit(&self, oid: &str) -> Result<(), TrunkError> {
        trunk_git::checkout::commit(&self.repo(), oid.parse()?)
    }

    /// Create an annotated tag at a specific OID
    pub(crate) fn create_tag(
        &self,
        oid: &str,
        tag_name: &str,
        message: &str,
    ) -> Result<(), TrunkError> {
        tag::create(&self.repo(), oid.parse()?, &tag_name.parse()?, message)
    }

    /// Delete a tag by name
    pub(crate) fn delete_tag(&self, tag_name: &str) -> Result<(), TrunkError> {
        tag::delete(&self.repo(), &tag_name.parse()?)
    }

    /// Cherry-pick a commit by OID onto the current branch (shells out to git CLI)
    pub(crate) fn cherry_pick(&self, oid: &str) -> Result<(), TrunkError> {
        cherry_pick::start(&self.repo(), oid.parse()?)
    }

    /// Finish a conflicted cherry-pick with the given message.
    pub(crate) fn cherry_pick_continue(&self, message: &str) -> Result<Conclusion, TrunkError> {
        Sequencer::CherryPick.conclude(&self.repo(), Some(message))
    }

    /// Continue a conflicted cherry-pick before any message is asked for.
    pub(crate) fn cherry_pick_continue_unasked(&self) -> Result<Conclusion, TrunkError> {
        Sequencer::CherryPick.conclude(&self.repo(), None)
    }

    /// Abort an in-progress cherry-pick, restoring a clean tree.
    pub(crate) fn cherry_pick_abort(&self) -> Result<(), TrunkError> {
        Sequencer::CherryPick.abort(&self.repo())
    }

    /// Stage a revert without committing (two-step begin); shells out to git CLI.
    /// Returns the default message read from `MERGE_MSG`.
    pub(crate) fn revert_commit_begin(&self, oid: &str) -> Result<Option<String>, TrunkError> {
        revert::start(&self.repo(), oid.parse()?)
    }

    /// Finish a staged revert with the edited message (git commit -m --cleanup=strip).
    pub(crate) fn revert_continue(&self, message: &str) -> Result<Conclusion, TrunkError> {
        Sequencer::Revert.conclude(&self.repo(), Some(message))
    }

    /// Continue a staged revert before any message is asked for.
    pub(crate) fn revert_continue_unasked(&self) -> Result<Conclusion, TrunkError> {
        Sequencer::Revert.conclude(&self.repo(), None)
    }

    /// Abort a staged revert (git revert --abort), restoring a clean tree.
    pub(crate) fn revert_abort(&self) -> Result<(), TrunkError> {
        Sequencer::Revert.abort(&self.repo())
    }

    /// Reset HEAD to a commit by OID
    pub(crate) fn reset_to_commit(&self, oid: &str, mode: ResetMode) -> Result<(), TrunkError> {
        reset(&self.repo(), oid.parse()?, mode)
    }

    /// Undo the last commit (soft reset HEAD~1) as a user who sees HEAD now and presses Undo,
    /// returning the commit it took back
    pub(crate) fn undo_commit(&self) -> Result<Undo, TrunkError> {
        let head = self.resolve_ref("HEAD").expect("HEAD did not resolve");
        self.undo_commit_on(&head)
    }

    /// Undo as a user who pressed Undo while HEAD was `expected_head`.
    pub(crate) fn undo_commit_on(&self, expected_head: &str) -> Result<Undo, TrunkError> {
        undo(&self.repo(), expected_head.parse()?)
    }

    /// Redo what `undo` took back, in this repository
    pub(crate) fn redo_commit(&self, undone: Undo) -> Result<(), TrunkError> {
        redo(&self.repo(), undone)
    }

    /// Check whether the current HEAD commit can be undone
    pub(crate) fn check_undo_available(&self) -> Result<bool, TrunkError> {
        undo::is_available(&self.repo())
    }
}
