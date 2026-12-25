use trunk_git::test_repo::leave_out;

use crate::common::context::TestContext;

/// As `git sparse-checkout set --no-cone '/*' '!/a'`.
pub(crate) fn leave_a_out(ctx: &TestContext) {
    let repo = ctx.repo();
    repo.config()
        .unwrap()
        .set_bool("core.sparseCheckout", true)
        .unwrap();
    std::fs::write(repo.path().join("info/sparse-checkout"), "/*\n!/a\n").unwrap();
    leave_out(&repo, "a");
}
