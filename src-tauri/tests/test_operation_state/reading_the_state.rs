use trunk_lib::operation::in_progress::OperationType;

use crate::common::conflicts::conflicted_file_txt;
use crate::common::context::TestContext;

#[test]
fn clean_repo_returns_none_operation_type() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .build();

    let info = ctx.get_operation_state();
    assert_eq!(info.op_type, OperationType::None);
    assert!(info.source_branch.is_none());
    assert!(info.target_branch.is_none());
    assert!(info.progress.is_none());
}

#[test]
fn merge_in_progress_reports_merge_state() {
    let ctx = conflicted_file_txt();

    // Write MERGE_MSG manually (libgit2 merge does not create it; git CLI does)
    let repo = ctx.repo();
    let git_dir = repo.path();
    std::fs::write(git_dir.join("MERGE_MSG"), "Merge branch 'feature'\n").unwrap();

    let info = ctx.get_operation_state();
    assert_eq!(info.op_type, OperationType::Merge);
    assert_eq!(info.source_branch, Some("feature".to_string()));
    assert_eq!(info.target_branch, Some("main".to_string()));
    assert!(info.progress.is_none());
}
