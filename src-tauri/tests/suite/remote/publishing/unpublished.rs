use crate::common::context::TestContext;

pub(super) fn on_a_branch_the_remote_lacks() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("topic")
        .checkout("topic")
        .with_file("topic.txt", "topic work")
        .with_commit("Topic commit")
        .with_remote("origin")
        .build()
}
