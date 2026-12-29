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
    let ctx = one_guide();
    stage_a_new_link(&ctx);
    commit_files(&ctx.repo(), &[]);

    ctx
}

pub(super) fn stage_a_new_link(ctx: &TestContext) {
    ctx.write("CLAUDE.md", "");
    stage_link(&ctx.repo(), "CLAUDE.md", "AGENTS.md");
}

impl TestContext {
    pub(super) fn delete(&self, name: &str) {
        remove_file(self.repo_path().join(name)).unwrap();
    }
}
