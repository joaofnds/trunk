use trunk_git::error::Code;
use trunk_git::test_repo::{fixture, keep_an_unreadable_git_file, keep_git_files};

use super::*;

#[test]
fn a_rebase_whose_branch_will_not_read_is_not_reported_without_one() {
    let (_dir, repo) = fixture();
    keep_an_unreadable_git_file(&repo, "rebase-merge/head-name");

    let refused = OperationInfo::read(&repo).unwrap_err();

    assert_eq!(refused.code, Code::IoError);
}

#[test]
fn a_merge_whose_message_will_not_read_is_not_reported_without_a_source() {
    let (_dir, repo) = fixture();
    keep_git_files(&repo, &[("MERGE_HEAD", "")]);
    keep_an_unreadable_git_file(&repo, "MERGE_MSG");

    let refused = OperationInfo::read(&repo).unwrap_err();

    assert_eq!(refused.code, Code::IoError);
}
