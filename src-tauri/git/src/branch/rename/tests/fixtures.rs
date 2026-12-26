use crate::test_repo::TestRepository;
use crate::test_repo::histories::feature_two_ahead;

pub(crate) fn feature_with(own: &[(&str, &str)]) -> TestRepository {
    let repository = feature_two_ahead();
    repository.add_branch_settings("feature", own);

    repository
}
