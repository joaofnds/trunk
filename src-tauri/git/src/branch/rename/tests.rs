mod fixtures;

use fixtures::feature_with;

use super::rename;
use crate::error::Code;
use crate::test_repo::histories::feature_two_ahead;
use crate::test_repo::{branch, git, settings};

const TWO_MERGES: [(&str, &str); 3] = [
    ("remote", "origin"),
    ("merge", "refs/heads/one"),
    ("merge", "refs/heads/two"),
];

#[test]
fn the_branch_keeps_its_commit_under_the_new_name() {
    let repository = feature_two_ahead();
    let tip = repository.id_of("feature");

    rename(&repository.repo(), &branch("feature"), "renamed").unwrap();

    assert_eq!(repository.id_of("renamed"), tip);
    repository.assert_branch_not_exists("feature");
}

#[test]
fn the_branch_keeps_its_settings_under_the_new_name() {
    let repository = feature_with(&TWO_MERGES);

    rename(&repository.repo(), &branch("feature"), "renamed").unwrap();

    assert_eq!(repository.branch_settings("renamed"), settings(TWO_MERGES));
    assert_eq!(repository.branch_settings("feature"), []);
}

#[test]
fn a_branch_named_under_it_keeps_its_own_settings() {
    let repository = feature_two_ahead();
    git(repository.repo_path(), &["branch", "feature.x"]);
    repository.add_branch_settings("feature.x", &[("remote", "upstream")]);

    rename(&repository.repo(), &branch("feature"), "renamed").unwrap();

    assert_eq!(
        repository.branch_settings("feature.x"),
        settings([("remote", "upstream")])
    );
    assert_eq!(repository.branch_settings("renamed.x"), []);
}

#[test]
fn settings_an_earlier_branch_left_under_the_new_name_are_dropped() {
    let repository = feature_with(&[("remote", "origin")]);
    repository.add_branch_settings("renamed", &[("remote", "old"), ("rebase", "true")]);

    rename(&repository.repo(), &branch("feature"), "renamed").unwrap();

    assert_eq!(
        repository.branch_settings("renamed"),
        settings([("remote", "origin")])
    );
}

#[test]
fn a_name_another_branch_has_is_refused() {
    let repository = feature_two_ahead();

    let refused = rename(&repository.repo(), &branch("feature"), "main").unwrap_err();

    assert_eq!(refused.code, Code::BranchExists);
    repository.assert_branch_exists("feature");
}

#[test]
fn a_name_git_makes_no_branch_with_is_refused() {
    let repository = feature_two_ahead();

    let refused = rename(&repository.repo(), &branch("feature"), "-x").unwrap_err();

    assert_eq!(refused.code, Code::InvalidBranchName);
    repository.assert_branch_exists("feature");
}

#[test]
fn a_rename_git_refuses_keeps_the_branch_and_its_settings_under_the_old_name() {
    let repository = feature_with(&TWO_MERGES);
    let _writer = repository.hold_branch("renamed");

    let refused = rename(&repository.repo(), &branch("feature"), "renamed").unwrap_err();

    assert_eq!(refused.code, Code::GitLocked);
    repository.assert_branch_exists("feature");
    assert_eq!(repository.branch_settings("feature"), settings(TWO_MERGES));
    assert_eq!(repository.branch_settings("renamed"), []);
}

#[test]
fn settings_that_will_not_write_leave_the_branch_under_its_old_name() {
    let repository = feature_with(&[("remote", "origin")]);
    let _writer = repository.hold_config();

    let refused = rename(&repository.repo(), &branch("feature"), "renamed").unwrap_err();

    assert_eq!(refused.code, Code::GitLocked);
    repository.assert_branch_exists("feature");
    repository.assert_branch_not_exists("renamed");
    assert_eq!(
        repository.branch_settings("feature"),
        settings([("remote", "origin")])
    );
}
