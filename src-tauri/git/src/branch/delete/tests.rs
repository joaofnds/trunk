mod again;
mod with_its_worktree;

use super::DeletedBranch;
use crate::error::Code;
use crate::test_repo::histories::{feature_two_ahead, one_commit};
use crate::test_repo::{Session, add_to_config, git, settings};

const TWO_MERGES: [(&str, &str); 3] = [
    ("remote", "origin"),
    ("merge", "refs/heads/one"),
    ("merge", "refs/heads/two"),
];

#[test]
fn the_branch_is_gone() {
    let session = Session::over(feature_two_ahead());

    session.delete("feature").unwrap();

    session.repository.assert_branch_not_exists("feature");
}

#[test]
fn what_was_deleted_is_told_with_where_head_was() {
    let session = Session::over(feature_two_ahead());
    let [tip, head] = ["feature", "HEAD"].map(|name| session.repository.id_of(name));

    let deleted = session.delete("feature").unwrap();

    assert_eq!(
        deleted,
        DeletedBranch {
            deletion: deleted.deletion,
            name: "feature".parse().unwrap(),
            tip,
            head_oid: Some(head),
        }
    );
}

#[test]
fn the_branch_that_is_checked_out_is_refused() {
    let session = Session::over(one_commit());

    let error = session.delete("main").unwrap_err();

    assert_eq!(error.code, Code::CannotDeleteHead);
    session.repository.assert_branch_exists("main");
}

mod its_settings {
    use super::*;

    #[test]
    fn are_gone_with_it() {
        let session = Session::over(feature_two_ahead());
        session
            .repository
            .add_branch_settings("feature", &TWO_MERGES);

        session.delete("feature").unwrap();

        assert_eq!(session.repository.branch_settings("feature"), []);
    }

    #[test]
    fn are_gone_when_one_is_written_with_no_value() {
        let session = Session::over(feature_two_ahead());
        add_to_config(&session.repository.repo(), "[branch \"feature\"]\n\tflag\n");

        session.delete("feature").unwrap();

        assert_eq!(session.repository.branch_settings("feature"), []);
    }

    #[test]
    fn stay_with_a_branch_named_under_it() {
        let session = Session::over(feature_two_ahead());
        git(session.repository.repo_path(), &["branch", "feature.x"]);
        session
            .repository
            .add_branch_settings("feature.x", &[("remote", "upstream")]);

        session.delete("feature").unwrap();

        assert_eq!(
            session.repository.branch_settings("feature.x"),
            settings([("remote", "upstream")])
        );
    }

    #[test]
    fn are_found_past_another_branchs_that_is_written_with_no_value() {
        let session = Session::over(feature_two_ahead());
        add_to_config(&session.repository.repo(), "[branch \"other\"]\n\tflag\n");

        session.delete("feature").unwrap();

        session.repository.assert_branch_not_exists("feature");
    }
}

mod when_it_cannot_be_deleted {
    use super::*;

    #[test]
    fn a_repeated_setting_written_once_with_no_value_keeps_the_branch() {
        let session = Session::over(feature_two_ahead());
        add_to_config(
            &session.repository.repo(),
            "[branch \"feature\"]\n\tflag\n\tflag = false\n\tremote = origin\n",
        );

        let error = session.delete("feature").unwrap_err();

        assert_eq!(error.code, Code::SettingsUnsupported);
        session.repository.assert_branch_exists("feature");
        assert_eq!(
            session.repository.branch_settings("feature"),
            settings([("flag", "true"), ("flag", "false"), ("remote", "origin")])
        );
    }

    #[test]
    fn settings_another_git_is_writing_keep_the_branch() {
        let session = Session::over(feature_two_ahead());
        session
            .repository
            .add_branch_settings("feature", &TWO_MERGES);
        let _held = session.repository.hold_config();

        let error = session.delete("feature").unwrap_err();

        assert_eq!(error.code, Code::GitLocked);
        session.repository.assert_branch_exists("feature");
        assert_eq!(
            session.repository.branch_settings("feature"),
            settings(TWO_MERGES)
        );
    }

    #[test]
    fn a_branch_another_git_is_moving_keeps_every_setting() {
        let session = Session::over(feature_two_ahead());
        session
            .repository
            .add_branch_settings("feature", &TWO_MERGES);
        let _held = session.repository.hold_branch("feature");

        let error = session.delete("feature").unwrap_err();

        assert_eq!(error.code, Code::GitLocked);
        session.repository.assert_branch_exists("feature");
        assert_eq!(
            session.repository.branch_settings("feature"),
            settings(TWO_MERGES)
        );
    }
}
