use std::fs;
use std::path::PathBuf;

use trunk_git::commit_id::CommitId;

use super::objects::loose_object;
use crate::test_context::TestContext;

/// An object a repository lost and can be given back, as a fetch gives one back.
pub(crate) struct LostObject {
    path: PathBuf,
    content: Vec<u8>,
}

impl LostObject {
    pub(crate) fn from(ctx: &TestContext, oid: CommitId) -> Self {
        let path = loose_object(ctx, oid);
        let content = fs::read(&path).unwrap();
        fs::remove_file(&path).unwrap();

        Self { path, content }
    }

    pub(crate) fn give_back(self) {
        fs::write(self.path, self.content).unwrap();
    }
}
