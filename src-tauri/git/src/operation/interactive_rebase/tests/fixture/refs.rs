use crate::commit_id::CommitId;
use crate::test_repo::TestRepository;

pub(in super::super) fn point_at(repository: &TestRepository, name: &str, commit: CommitId) {
    repository
        .repo()
        .reference(name, commit.oid(), false, "fixture")
        .unwrap();
}

pub(in super::super) fn alias(repository: &TestRepository, name: &str, target: &str) {
    repository
        .repo()
        .reference_symbolic(name, target, false, "fixture")
        .unwrap();
}
