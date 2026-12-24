use crate::common::context::TestContext;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::stash::{self, Stash};

impl TestContext {
    pub(crate) fn list_stashes(&self) -> Result<Vec<Stash>, TrunkError> {
        stash::list(&mut self.repo())
    }

    pub(crate) fn stash_save(&self, message: &str) -> Result<(), TrunkError> {
        stash::save_staged(&self.repo(), message)
    }

    /// The most recent stash, for tests whose subject is not which entry is picked.
    pub(crate) fn top_stash_oid(&self) -> CommitId {
        self.list_stashes().unwrap()[0].oid
    }

    pub(crate) fn stash_pop(&self, oid: CommitId) -> Result<(), TrunkError> {
        stash::pop(&mut self.repo(), oid)
    }

    pub(crate) fn stash_apply(&self, oid: CommitId) -> Result<(), TrunkError> {
        stash::apply(&mut self.repo(), oid)
    }

    pub(crate) fn stash_drop(&self, oid: CommitId) -> Result<(), TrunkError> {
        stash::drop(&mut self.repo(), oid)
    }
}
