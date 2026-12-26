use crate::common::context::TestContext;

pub(super) fn lock_the_stash_list(ctx: &TestContext) {
    std::fs::write(ctx.repo_path().join(".git/refs/stash.lock"), "").unwrap();
}
