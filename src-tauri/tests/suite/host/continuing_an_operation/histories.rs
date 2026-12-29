use crate::common::context::TestContext;

pub(super) fn oldest_commit_oid(context: &TestContext) -> String {
    let repo = context.repo();
    let mut walk = repo.revwalk().unwrap();
    walk.push_head().unwrap();

    walk.last().unwrap().unwrap().to_string()
}
