use crate::operation::in_progress::{Operation, OperationCommit};
use crate::test_repo::histories::{TwoCommits, two_commits};
use crate::test_repo::keep_git_files;

pub(super) fn assert_on_the_second_commit(
    head: &str,
    operation: impl FnOnce(Option<OperationCommit>) -> Operation,
) {
    let TwoCommits {
        repository, second, ..
    } = two_commits();
    keep_git_files(&repository.repo(), &[(head, &format!("{second}\n"))]);

    let under_way = Operation::under_way(&repository.repo()).unwrap();

    let commit = Some(OperationCommit {
        oid: second,
        summary: "Second commit".to_owned(),
    });
    assert_eq!(under_way, Some(operation(commit)));
}
