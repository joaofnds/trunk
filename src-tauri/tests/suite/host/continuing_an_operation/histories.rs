use crate::common::context::TestContext;

pub(super) fn oldest_commit_oid(ctx: &TestContext) -> String {
    let repo = ctx.repo();
    let mut walk = repo.revwalk().unwrap();
    walk.push_head().unwrap();

    walk.last().unwrap().unwrap().to_string()
}
