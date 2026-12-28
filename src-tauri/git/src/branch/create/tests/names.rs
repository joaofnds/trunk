use super::fixtures::{assert_nothing_moved, refusal_of};
use super::*;
use crate::error::TrunkError;
use crate::test_repo::histories::feature_changing_a_and_b;
use crate::test_repo::{git, keep_git_files};

#[test]
fn one_under_another_branchs_name_is_refused() {
    let repository = feature_changing_a_and_b();

    let refused = refusal_of("feature/x", &repository);

    assert_eq!(
        refused,
        TrunkError::new(
            Code::BranchExists,
            "A branch named 'feature' already exists, so 'feature/x' cannot be created"
        )
    );
    assert_nothing_moved(&repository);
}

#[test]
fn one_that_another_branch_is_named_under_is_refused() {
    let repository = feature_changing_a_and_b();
    git(repository.repo_path(), &["branch", "x/y"]);

    let refused = refusal_of("x", &repository);

    assert_eq!(
        refused,
        TrunkError::new(
            Code::BranchExists,
            "A branch named 'x/y' already exists, so 'x' cannot be created"
        )
    );
    assert_nothing_moved(&repository);
}

/// On a case-insensitive filesystem `Feature/x` needs the directory that the file
/// `feature` already takes, so the refusal names `feature` rather than a path.
#[test]
fn one_under_another_branchs_name_but_for_its_case_is_refused_where_case_is_ignored() {
    let repository = feature_changing_a_and_b();
    repository.set_config(&[("core.ignorecase", "true")]);

    let refused = refusal_of("Feature/x", &repository);

    assert_eq!(
        refused,
        TrunkError::new(
            Code::BranchExists,
            "A branch named 'feature' already exists, so 'Feature/x' cannot be created"
        )
    );
    assert_nothing_moved(&repository);
}

#[test]
fn one_git_makes_no_branch_with_is_refused() {
    let repository = feature_changing_a_and_b();

    let refused = refusal_of("bad..name", &repository);

    assert_eq!(refused.code, Code::InvalidBranchName);
    assert_nothing_moved(&repository);
}

#[test]
fn one_already_taken_is_refused_before_the_edits_in_the_way_are() {
    let repository = feature_changing_a_and_b();
    let feature = repository.id_of("feature");
    repository.write("a", "edit");

    let refused = create(&repository.repo(), "feature", Some(feature), REFUSING_EDITS).unwrap_err();

    assert_eq!(
        refused,
        TrunkError::new(
            Code::BranchExists,
            "A branch named 'feature' already exists"
        )
    );
    repository.assert_head_at("main");
    repository.assert_file_content("a", "edit");
}

#[test]
fn one_that_only_begins_as_another_branchs_does_is_free() {
    let repository = feature_changing_a_and_b();

    create(&repository.repo(), "feature-two", None, REFUSING_EDITS).unwrap();

    repository.assert_head_at("feature-two");
}

/// A branch only `packed-refs` lists leaves no file `feature` where `Feature/x` needs a
/// directory, on a filesystem that ignores case as well.
#[test]
fn one_under_another_branchs_name_but_for_its_case_is_free_where_case_counts() {
    let repository = one_commit();
    let packed = format!("{} refs/heads/feature\n", repository.id_of("main"));
    keep_git_files(&repository.repo(), &[("packed-refs", &packed)]);
    repository.set_config(&[("core.ignorecase", "false")]);

    create(&repository.repo(), "Feature/x", None, REFUSING_EDITS).unwrap();

    repository.assert_head_at("Feature/x");
}
