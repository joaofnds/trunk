use crate::common::conflicts::conflicted_file_txt;
use crate::common::context::TestContext;
use trunk_git::mid_operation::has_unmerged_paths;

#[test]
fn detects_unmerged_paths_in_a_conflicted_worktree() {
    let ctx = conflicted_file_txt();

    assert!(has_unmerged_paths(&ctx.repo()).unwrap());
}

#[test]
fn reports_no_unmerged_paths_in_a_clean_worktree() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .build();

    assert!(!has_unmerged_paths(&ctx.repo()).unwrap());
}
