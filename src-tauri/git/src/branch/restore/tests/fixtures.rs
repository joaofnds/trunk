use crate::branch::DeletedBranch;
use crate::test_repo::Session;
use crate::test_repo::histories::feature_two_ahead;

/// `feature`, which had the settings `own`, deleted from [`feature_two_ahead`].
pub(crate) fn feature_deleted_with(own: &[(&str, &str)]) -> (Session, DeletedBranch) {
    let session = Session::over(feature_two_ahead());
    session.repository.add_branch_settings("feature", own);
    let deleted = session.delete("feature").unwrap();

    (session, deleted)
}
