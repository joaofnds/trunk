use crate::error::Code;
use crate::test_repo::histories::feature_two_ahead;
use crate::test_repo::{Session, git};

#[test]
fn a_restored_branch_is_gone_again() {
    let session = Session::over(feature_two_ahead());
    let deleted = session.delete("feature").unwrap();
    session.restore(&deleted).unwrap();

    let again = session.delete_again(&deleted).unwrap();

    session.repository.assert_branch_not_exists("feature");
    assert_eq!(again.tip, deleted.tip);
}

#[test]
fn a_branch_that_moved_since_the_undo_stays() {
    let session = Session::over(feature_two_ahead());
    let deleted = session.delete("feature").unwrap();
    session.restore(&deleted).unwrap();
    git(
        session.repository.repo_path(),
        &["branch", "--force", "feature", "main"],
    );

    let error = session.delete_again(&deleted).unwrap_err();

    assert_eq!(error.code, Code::RedoStale);
    assert_eq!(
        session.repository.id_of("feature"),
        session.repository.id_of("main")
    );
}

#[test]
fn a_branch_checked_out_since_the_undo_stays() {
    let session = Session::over(feature_two_ahead());
    let deleted = session.delete("feature").unwrap();
    session.restore(&deleted).unwrap();
    git(session.repository.repo_path(), &["switch", "feature"]);

    let error = session.delete_again(&deleted).unwrap_err();

    assert_eq!(error.code, Code::CannotDeleteHead);
    assert_eq!(session.repository.id_of("feature"), deleted.tip);
}

#[test]
fn a_branch_already_gone_is_reported() {
    let session = Session::over(feature_two_ahead());
    let deleted = session.delete("feature").unwrap();

    let error = session.delete_again(&deleted).unwrap_err();

    assert_eq!(error.code, Code::RedoMissing);
}
