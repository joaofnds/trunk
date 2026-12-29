use super::commits::commit_file;
use crate::common::context::TestContext;

pub(super) fn one_commit() -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build()
}

pub(super) fn two_branches() -> TestContext {
    TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .build()
}

pub(super) fn feature_diverged_from_main() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .build()
}

pub(super) fn main_behind_feature() -> TestContext {
    let context = one_commit();
    context.create_branch("feature", None).unwrap();
    commit_file(&context, "feature.txt");
    context.checkout_branch("main").unwrap();

    context
}
