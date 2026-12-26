use crate::operation::in_progress::Operation;
use crate::test_repo::stops::merge_stopped_on_a_conflict;
use crate::test_repo::{TestRepository, keep_git_files};

pub(super) fn stopped_with_message(message: &str) -> TestRepository {
    let repository = merge_stopped_on_a_conflict();
    keep_git_files(&repository.repo(), &[("MERGE_MSG", message)]);

    repository
}

pub(super) fn into_main(source: Option<&str>) -> Operation {
    Operation::Merge {
        source: source.map(str::to_owned),
        target: Some("main".to_owned()),
    }
}
