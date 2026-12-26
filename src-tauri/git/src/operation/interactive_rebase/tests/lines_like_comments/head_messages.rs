use crate::test_repo::TestRepository;

pub(super) fn message_of_head(repository: &TestRepository) -> String {
    repository.commit_at("HEAD").message.trim_end().to_owned()
}
