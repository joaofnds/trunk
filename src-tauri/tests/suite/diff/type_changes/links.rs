use trunk_git::diff::Origin;
use trunk_git::test_repo::{commit_files, head_commit, stage_link};
use trunk_lib::file_diff::FileDiff;

use crate::common::context::TestContext;

pub(super) fn one_file() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit("first")
        .build()
}

pub(super) fn commit_as_a_link(ctx: &TestContext) -> String {
    let repo = ctx.repo();
    stage_link(&repo, "a.txt", "elsewhere");
    commit_files(&repo, &[]);

    head_commit(&repo).to_string()
}

pub(super) fn changed_lines(file: &FileDiff) -> Vec<(Origin, &str)> {
    file.hunks
        .iter()
        .flat_map(|hunk| &hunk.lines)
        .filter(|line| line.origin != Origin::NoNewline)
        .map(|line| (line.origin, line.content.trim_end()))
        .collect()
}
