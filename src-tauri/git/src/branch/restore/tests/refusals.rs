use super::fixtures::feature_deleted_with;
use crate::error::{Code, TrunkError};
use crate::test_repo::histories::feature_two_ahead;
use crate::test_repo::{Session, delete_loose_object, git, settings};

const TWO_MERGES: [(&str, &str); 3] = [
    ("remote", "origin"),
    ("merge", "refs/heads/one"),
    ("merge", "refs/heads/two"),
];

#[test]
fn a_branch_made_since_under_its_name_stays_as_it_is() {
    let (session, deleted) = feature_deleted_with(&[("remote", "origin")]);
    let repository = &session.repository;
    git(repository.repo_path(), &["branch", "feature"]);
    repository.add_branch_settings("feature", &[("remote", "upstream")]);

    let error = session.restore(&deleted).unwrap_err();

    assert_eq!(error.code, Code::BranchExists);
    assert_eq!(repository.id_of("feature"), repository.id_of("main"));
    assert_eq!(
        repository.branch_settings("feature"),
        settings([("remote", "upstream")])
    );
}

#[test]
fn a_branch_made_since_in_a_folder_of_its_name_has_taken_it() {
    let (session, deleted) = feature_deleted_with(&TWO_MERGES);
    let repository = &session.repository;
    git(repository.repo_path(), &["branch", "feature/x"]);

    let error = session.restore(&deleted).unwrap_err();

    assert_eq!(
        error,
        TrunkError::new(
            Code::BranchExists,
            "A branch made since the delete has taken the name 'feature', so the deleted one was not restored"
        )
    );
    repository.assert_branch_not_exists("feature");
    assert_eq!(repository.branch_settings("feature"), []);
}

#[test]
fn a_commit_the_repository_no_longer_has_brings_nothing_back() {
    let (session, deleted) = feature_deleted_with(&[("remote", "origin")]);
    let repository = &session.repository;
    delete_loose_object(&repository.repo(), deleted.tip.oid());

    let error = session.restore(&deleted).unwrap_err();

    assert_eq!(error.code, Code::RestoreMissing);
    repository.assert_branch_not_exists("feature");
    assert_eq!(repository.branch_settings("feature"), []);
}

#[test]
fn a_delete_already_undone_is_not_undone_twice() {
    let (session, deleted) = feature_deleted_with(&[]);
    session.restore(&deleted).unwrap();
    session.delete("feature").unwrap();

    let error = session.restore(&deleted).unwrap_err();

    assert_eq!(error.code, Code::RestoreMissing);
    session.repository.assert_branch_not_exists("feature");
}

#[test]
fn a_delete_made_from_another_worktree_is_not_undone_from_this_one() {
    let session = Session::over(feature_two_ahead());
    git(session.repository.repo_path(), &["branch", "parked"]);
    let linked = session.repository.add_linked_worktree("wt", "parked");
    let deleted = session.delete_from(&linked, "feature").unwrap();

    let error = session.restore(&deleted).unwrap_err();

    assert_eq!(error.code, Code::RestoreMissing);
    session.repository.assert_branch_not_exists("feature");
}

#[test]
fn head_that_moved_since_undo_was_pressed_brings_nothing_back() {
    let (session, deleted) = feature_deleted_with(&[]);
    let repository = &session.repository;
    let seen = repository.id_of("HEAD");
    git(
        repository.repo_path(),
        &["update-ref", "refs/heads/main", &deleted.tip.to_string()],
    );

    let error = session.restore_seen_at(&deleted, Some(seen)).unwrap_err();

    assert_eq!(error.code, Code::UndoStale);
    repository.assert_branch_not_exists("feature");
}

#[test]
fn a_branch_another_git_is_writing_leaves_no_settings() {
    let (session, deleted) = feature_deleted_with(&TWO_MERGES);
    let _held = session.repository.hold_branch("feature");

    let error = session.restore(&deleted).unwrap_err();

    assert_eq!(error.code, Code::GitLocked);
    assert_eq!(session.repository.branch_settings("feature"), []);
}

#[test]
fn a_branch_another_git_is_writing_leaves_the_settings_written_since_as_they_are() {
    let (session, deleted) = feature_deleted_with(&TWO_MERGES);
    let repository = &session.repository;
    repository.add_branch_settings("feature", &[("remote", "upstream")]);
    let _held = repository.hold_branch("feature");

    let error = session.restore(&deleted).unwrap_err();

    assert_eq!(error.code, Code::GitLocked);
    assert_eq!(
        repository.branch_settings("feature"),
        settings([("remote", "upstream")])
    );
}

mod when_another_git_is_writing_the_settings {
    use super::*;

    #[test]
    fn there_is_no_branch() {
        let (session, deleted) = feature_deleted_with(&[("remote", "origin")]);
        let _held = session.repository.hold_config();

        let error = session.restore(&deleted).unwrap_err();

        assert_eq!(error.code, Code::GitLocked);
        session.repository.assert_branch_not_exists("feature");
    }

    #[test]
    fn the_delete_can_still_be_undone() {
        let (session, deleted) = feature_deleted_with(&[("remote", "origin")]);
        let held = session.repository.hold_config();
        session.restore(&deleted).unwrap_err();
        drop(held);

        session.restore(&deleted).unwrap();

        assert_eq!(
            session.repository.branch_settings("feature"),
            settings([("remote", "origin")])
        );
    }
}
