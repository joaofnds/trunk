use crate::common::context::TestContext;

pub(super) fn lock_the_stash_list(context: &TestContext) {
    context.write(".git/refs/stash.lock", "");
}
