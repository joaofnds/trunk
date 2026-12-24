use crate::common::context::TestContext;

/// The rename commit and the commit before it, as oid strings, for the compare
/// surfaces that diff any two trees.
pub(crate) fn head_and_parent(ctx: &TestContext) -> (String, String) {
    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();

    (
        head.parent(0).unwrap().id().to_string(),
        head.id().to_string(),
    )
}

pub(crate) fn head_oid(ctx: &TestContext) -> String {
    let repo = ctx.repo();
    let oid = repo.head().unwrap().peel_to_commit().unwrap().id();
    oid.to_string()
}
