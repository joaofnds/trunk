use crate::error::TrunkError;
use crate::git_process::on_path;
use crate::operation::revert;
use crate::operation::sequencer::{Conclusion, Sequencer};
use crate::test_repo::TestRepository;
use crate::test_repo::histories::two_commits;

/// Undoing the second commit, which added `second.txt`.
pub(super) fn waiting_for_its_message() -> TestRepository {
    let repository = two_commits().repository;
    revert::start(&repository.repo(), repository.id_of("HEAD"), on_path).unwrap();

    repository
}

pub(super) fn conclude_revert(
    repository: &TestRepository,
    message: Option<&str>,
) -> Result<Conclusion, TrunkError> {
    Sequencer::Revert.conclude(&repository.repo(), message, on_path)
}
