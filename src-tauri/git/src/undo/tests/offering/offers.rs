use crate::branch;
use crate::git_process::on_path;
use crate::operation::commit;
use crate::operation::commit::NewMessage;
use crate::test_repo::checkouts::REFUSING_EDITS;
use crate::test_repo::{TestRepository, stage};
use crate::undo::{CommitToUndo, commit_to_undo};

pub(super) fn is_offered(repository: &TestRepository) -> bool {
    offered(repository).is_some()
}

pub(super) fn offered(repository: &TestRepository) -> Option<CommitToUndo> {
    commit_to_undo(&repository.repo()).unwrap()
}

pub(super) fn commit_a_file(repository: &TestRepository, name: &str) {
    stage(&repository.repo(), &[(name, name)]);
    let message = NewMessage {
        subject: format!("Add {name}"),
        body: None,
    };

    commit::create(&repository.repo(), &message, on_path).unwrap();
}

pub(super) fn check_out_feature(repository: &TestRepository) {
    branch::check_out(
        &repository.repo(),
        &"feature".parse().unwrap(),
        REFUSING_EDITS,
    )
    .unwrap();
}
