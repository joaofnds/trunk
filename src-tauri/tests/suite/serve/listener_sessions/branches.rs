use crate::common::context::TestContext;

pub(super) fn a_repository_with_a_branch() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "a")
        .with_commit("on main")
        .with_branch("topic")
        .checkout("topic")
        .with_file("b.txt", "b")
        .with_commit("on topic")
        .checkout("main")
        .build()
}
