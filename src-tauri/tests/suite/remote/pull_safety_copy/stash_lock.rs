use crate::common::context::TestContext;

pub(super) fn lock_the_stash_list(ctx: &TestContext) {
    ctx.write(".git/refs/stash.lock", "");
}
