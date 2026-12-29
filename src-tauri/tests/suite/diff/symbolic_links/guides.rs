use std::fs::remove_file;

use trunk_git::test_repo::{commit_files, stage_link};

use crate::common::context::TestContext;

pub(super) fn one_guide() -> TestContext {
    TestContext::builder()
        .with_file("AGENTS.md", "# Guide\n")
        .with_commit("Add the guide")
        .build()
}

pub(super) fn linked_guide() -> TestContext {
    let context = one_guide();
    stage_a_new_link(&context);
    commit_files(&context.repo(), &[]);

    context
}

pub(super) fn stage_a_new_link(context: &TestContext) {
    context.write("CLAUDE.md", "");
    stage_link(&context.repo(), "CLAUDE.md", "AGENTS.md");
}

impl TestContext {
    pub(super) fn delete(&self, name: &str) {
        remove_file(self.repo_path().join(name)).unwrap();
    }
}
