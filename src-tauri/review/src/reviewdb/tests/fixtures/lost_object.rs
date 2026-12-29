use std::fs;
use std::path::PathBuf;

use trunk_git::commit_id::CommitId;

use super::objects::loose_object;
use crate::test_context::TestContext;

pub(crate) struct LostObject {
    path: PathBuf,
    bytes: Vec<u8>,
}

impl LostObject {
    pub(crate) fn from(context: &TestContext, oid: CommitId) -> Self {
        let path = loose_object(context, oid);
        let bytes = fs::read(&path).unwrap();
        fs::remove_file(&path).unwrap();

        Self { path, bytes }
    }

    pub(crate) fn give_back(self) {
        fs::write(self.path, self.bytes).unwrap();
    }
}
