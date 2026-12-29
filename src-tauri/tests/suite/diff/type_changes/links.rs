use trunk_git::test_repo::{commit_files, head_commit, stage_link};

use crate::common::context::TestContext;

pub(super) fn one_file() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit("first")
        .build()
}

pub(super) fn commit_as_a_link(context: &TestContext) -> String {
    let repo = context.repo();
    stage_link(&repo, "a.txt", "elsewhere");
    commit_files(&repo, &[]);

    head_commit(&repo).to_string()
}
