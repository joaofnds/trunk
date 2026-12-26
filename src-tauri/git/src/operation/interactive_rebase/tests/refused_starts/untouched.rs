use crate::commit_id::CommitId;
use crate::test_repo::TestRepository;
use crate::test_repo::stops::is_rebasing;

pub(super) fn assert_untouched(repository: &TestRepository, before: CommitId) {
    assert!(!is_rebasing(repository));
    repository.assert_head_at("main");
    assert_eq!(repository.id_of("HEAD"), before);
}
