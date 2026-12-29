use trunk_git::test_repo::head_commit;

use crate::common::context::TestContext;

pub(crate) fn one_commit() -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_commit("Initial commit")
        .build()
}

pub(crate) fn head_and_parent(context: &TestContext) -> (String, String) {
    let repo = context.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();

    (
        head.parent(0).unwrap().id().to_string(),
        head.id().to_string(),
    )
}

pub(crate) fn head_oid(context: &TestContext) -> String {
    head_commit(&context.repo()).to_string()
}
