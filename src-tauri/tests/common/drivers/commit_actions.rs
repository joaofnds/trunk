use crate::common::context::TestContext;
use trunk_git::error::TrunkError;
use trunk_git::operation::reset::{ResetMode, reset};
use trunk_git::tag;
use trunk_git::undo::{self, Undo};
use trunk_lib::operation::undo::{redo, undo};
use trunk_lib::operation::{Conclusion, Sequencer, cherry_pick, revert};
use trunk_lib::user_git;

impl TestContext {
    pub(crate) fn checkout_commit(&self, oid: &str) -> Result<(), TrunkError> {
        trunk_git::checkout::commit(&self.repo(), oid.parse()?, user_git::command)
    }

    pub(crate) fn create_tag(
        &self,
        oid: &str,
        tag_name: &str,
        message: &str,
    ) -> Result<(), TrunkError> {
        tag::create(&self.repo(), oid.parse()?, &tag_name.parse()?, message)
    }

    pub(crate) fn delete_tag(&self, tag_name: &str) -> Result<(), TrunkError> {
        tag::delete(&self.repo(), &tag_name.parse()?)
    }

    pub(crate) fn cherry_pick(&self, oid: &str) -> Result<(), TrunkError> {
        cherry_pick::start(&self.repo(), oid.parse()?)
    }

    pub(crate) fn cherry_pick_continue(&self, message: &str) -> Result<Conclusion, TrunkError> {
        Sequencer::CherryPick.conclude(&self.repo(), Some(message))
    }

    pub(crate) fn cherry_pick_continue_unasked(&self) -> Result<Conclusion, TrunkError> {
        Sequencer::CherryPick.conclude(&self.repo(), None)
    }

    pub(crate) fn cherry_pick_abort(&self) -> Result<(), TrunkError> {
        Sequencer::CherryPick.abort(&self.repo())
    }

    pub(crate) fn revert_commit_begin(&self, oid: &str) -> Result<Option<String>, TrunkError> {
        revert::start(&self.repo(), oid.parse()?)
    }

    pub(crate) fn revert_continue(&self, message: &str) -> Result<Conclusion, TrunkError> {
        Sequencer::Revert.conclude(&self.repo(), Some(message))
    }

    pub(crate) fn revert_continue_unasked(&self) -> Result<Conclusion, TrunkError> {
        Sequencer::Revert.conclude(&self.repo(), None)
    }

    pub(crate) fn revert_abort(&self) -> Result<(), TrunkError> {
        Sequencer::Revert.abort(&self.repo())
    }

    pub(crate) fn reset_to_commit(&self, oid: &str, mode: ResetMode) -> Result<(), TrunkError> {
        reset(&self.repo(), oid.parse()?, mode, user_git::command)
    }

    pub(crate) fn undo_commit(&self) -> Result<Undo, TrunkError> {
        let head = self.resolve_ref("HEAD").expect("HEAD did not resolve");
        self.undo_commit_on(&head)
    }

    pub(crate) fn undo_commit_on(&self, expected_head: &str) -> Result<Undo, TrunkError> {
        undo(&self.repo(), expected_head.parse()?)
    }

    pub(crate) fn redo_commit(&self, undone: Undo) -> Result<(), TrunkError> {
        redo(&self.repo(), undone)
    }

    pub(crate) fn check_undo_available(&self) -> Result<bool, TrunkError> {
        undo::is_available(&self.repo())
    }
}
