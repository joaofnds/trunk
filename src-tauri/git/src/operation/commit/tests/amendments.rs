use crate::git_process::on_path;
use crate::operation::commit::{AmendMessage, amend};
use crate::test_repo::TestRepository;

pub(super) fn amend_head(repository: &TestRepository, message: &AmendMessage) {
    amend(
        &repository.repo(),
        repository.id_of("HEAD"),
        message,
        on_path,
    )
    .unwrap();
}
