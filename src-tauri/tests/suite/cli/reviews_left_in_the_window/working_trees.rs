use std::path::Path;

use crate::common::context::TestContext;

pub(super) fn put_working_tree(context: &TestContext, elsewhere: &Path) {
    let elsewhere = elsewhere.canonicalize().unwrap();
    context
        .repo()
        .config()
        .unwrap()
        .set_str("core.worktree", elsewhere.to_str().unwrap())
        .unwrap();
}
