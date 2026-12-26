mod fixtures;
mod refusals;

use fixtures::feature_deleted_with;

use crate::test_repo::histories::feature_two_ahead;
use crate::test_repo::{Session, add_to_config, git, settings};

#[test]
fn the_branch_is_back_where_it_pointed() {
    let session = Session::over(feature_two_ahead());
    let tip = session.repository.id_of("feature");
    let deleted = session.delete("feature").unwrap();

    session.restore(&deleted).unwrap();

    assert_eq!(session.repository.id_of("feature"), tip);
}

#[test]
fn a_branch_deleted_before_head_had_a_commit_is_back() {
    let session = Session::over(feature_two_ahead());
    let tip = session.repository.id_of("feature");
    session
        .repository
        .repo()
        .set_head("refs/heads/orphan")
        .unwrap();
    let deleted = session.delete("feature").unwrap();

    session.restore(&deleted).unwrap();

    assert_eq!(deleted.head_oid, None);
    assert_eq!(session.repository.id_of("feature"), tip);
}

mod its_settings {
    use super::*;

    #[test]
    fn track_its_upstream_again() {
        let upstream = [("remote", "origin"), ("merge", "refs/heads/feature")];
        let (session, deleted) = feature_deleted_with(&upstream);

        session.restore(&deleted).unwrap();

        assert_eq!(
            session.repository.branch_settings("feature"),
            settings(upstream)
        );
    }

    #[test]
    fn keep_every_value_of_a_repeated_one() {
        let two_merges = [("merge", "refs/heads/one"), ("merge", "refs/heads/two")];
        let (session, deleted) = feature_deleted_with(&two_merges);

        session.restore(&deleted).unwrap();

        assert_eq!(
            session.repository.branch_settings("feature"),
            settings(two_merges)
        );
    }

    #[test]
    fn say_true_where_one_was_written_with_no_value() {
        let session = Session::over(feature_two_ahead());
        add_to_config(&session.repository.repo(), "[branch \"feature\"]\n\tflag\n");
        let deleted = session.delete("feature").unwrap();

        session.restore(&deleted).unwrap();

        assert_eq!(
            session.repository.branch_settings("feature"),
            settings([("flag", "true")])
        );
    }

    #[test]
    fn take_none_of_a_branch_named_under_it() {
        let session = Session::over(feature_two_ahead());
        let repository = &session.repository;
        git(repository.repo_path(), &["branch", "feature.x"]);
        repository.add_branch_settings("feature", &[("remote", "origin")]);
        repository.add_branch_settings("feature.x", &[("remote", "upstream")]);
        let deleted = session.delete("feature").unwrap();

        session.restore(&deleted).unwrap();

        assert_eq!(
            repository.branch_settings("feature"),
            settings([("remote", "origin")])
        );
        assert_eq!(
            repository.branch_settings("feature.x"),
            settings([("remote", "upstream")])
        );
    }

    #[test]
    fn replace_what_was_written_under_its_name_since() {
        let (session, deleted) = feature_deleted_with(&[("remote", "origin")]);
        session
            .repository
            .add_branch_settings("feature", &[("remote", "upstream"), ("rebase", "true")]);

        session.restore(&deleted).unwrap();

        assert_eq!(
            session.repository.branch_settings("feature"),
            settings([("remote", "origin")])
        );
    }

    #[test]
    fn are_those_the_delete_being_undone_took() {
        let (session, first) = feature_deleted_with(&[("remote", "origin")]);
        let repository = &session.repository;
        git(
            repository.repo_path(),
            &["branch", "feature", &first.tip.to_string()],
        );
        repository.add_branch_settings("feature", &[("remote", "upstream")]);
        session.delete("feature").unwrap();

        session.restore(&first).unwrap();

        assert_eq!(
            repository.branch_settings("feature"),
            settings([("remote", "origin")])
        );
    }

    #[test]
    fn are_those_a_redone_delete_took() {
        let (session, deleted) = feature_deleted_with(&[("remote", "origin")]);
        session.restore(&deleted).unwrap();
        session
            .repository
            .add_branch_settings("feature", &[("merge", "refs/heads/feature")]);
        let again = session.delete_again(&deleted).unwrap();

        session.restore(&again).unwrap();

        assert_eq!(
            session.repository.branch_settings("feature"),
            settings([("remote", "origin"), ("merge", "refs/heads/feature")])
        );
    }
}
