use trunk_git::error::TrunkError;
use trunk_git::operation::cherry_pick;
use trunk_git::tag;
use trunk_git::undo::{Undo, redo, undo};
use trunk_lib::user_git;

use crate::common::context::TestContext;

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
        cherry_pick::start(&self.repo(), oid.parse()?, user_git::command)
    }

    pub(crate) fn undo_commit(&self) -> Result<Undo, TrunkError> {
        undo(&self.repo(), self.id_of("HEAD"), user_git::command)
    }

    pub(crate) fn redo_commit(&self, undone: Undo) -> Result<(), TrunkError> {
        redo(&self.repo(), undone, user_git::command)
    }
}
