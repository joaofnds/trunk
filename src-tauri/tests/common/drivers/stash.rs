use crate::common::context::TestContext;
use trunk_git::error::TrunkError;
use trunk_git::stash;
use trunk_lib::commands::stash::StashEntry;
use trunk_lib::commands::stash::list_stashes_inner;

impl TestContext {
    pub fn list_stashes(&self) -> Result<Vec<StashEntry>, TrunkError> {
        list_stashes_inner(self.path(), self.state_map())
    }

    pub fn stash_save(&self, message: &str) -> Result<(), TrunkError> {
        stash::save_staged(&self.state_map().open(self.path())?, message)
    }

    /// The most recent stash, for tests whose subject is not which entry is picked.
    pub fn top_stash_oid(&self) -> String {
        self.list_stashes().unwrap()[0].oid.clone()
    }

    pub fn stash_pop(&self, oid: &str) -> Result<(), TrunkError> {
        stash::pop(&mut self.state_map().open(self.path())?, oid.parse()?)
    }

    pub fn stash_apply(&self, oid: &str) -> Result<(), TrunkError> {
        stash::apply(&mut self.state_map().open(self.path())?, oid.parse()?)
    }

    pub fn stash_drop(&self, oid: &str) -> Result<(), TrunkError> {
        stash::drop(&mut self.state_map().open(self.path())?, oid.parse()?)
    }
}
