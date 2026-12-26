use crate::common::context::TestContext;

pub(super) fn four_commits() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "1")
        .with_commit("first")
        .with_file("a.txt", "2")
        .with_commit("second")
        .with_file("a.txt", "3")
        .with_commit("third")
        .with_file("a.txt", "4")
        .with_commit("fourth")
        .build()
}
