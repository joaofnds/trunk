use crate::common::context::TestContext;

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
