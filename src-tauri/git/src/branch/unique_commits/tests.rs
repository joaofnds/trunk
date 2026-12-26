mod fixtures;

use fixtures::only_on_feature;

use super::commits_only_on;
use crate::error::Code;
use crate::test_repo::histories::{feature_ahead, feature_two_ahead};
use crate::test_repo::{TestRepository, branch, git};

#[test]
fn counts_the_commits_no_other_ref_holds() {
    assert_eq!(only_on_feature(&feature_two_ahead()), 2);
}

#[test]
fn a_branch_the_repository_does_not_have_is_not_found() {
    let repository = feature_two_ahead();

    let refused = commits_only_on(&repository.repo(), &branch("missing")).unwrap_err();

    assert_eq!(refused.code, Code::GitNotFound);
}

mod counts_none {
    use super::*;

    #[test]
    fn once_another_branch_holds_them() {
        let repository = feature_two_ahead();
        git(repository.repo_path(), &["branch", "same", "feature"]);

        assert_eq!(only_on_feature(&repository), 0);
    }

    #[test]
    fn once_they_are_pushed() {
        let repository = TestRepository::builder()
            .with_file("file.txt", "hello")
            .with_commit("Initial commit")
            .with_branch("feature")
            .checkout("feature")
            .with_file("feature.txt", "feature work")
            .with_commit("Feature commit")
            .with_remote("origin")
            .with_pushed("origin", "feature")
            .checkout("main")
            .build();

        assert_eq!(only_on_feature(&repository), 0);
    }

    #[test]
    fn that_a_tag_holds() {
        let repository = feature_ahead();
        git(repository.repo_path(), &["tag", "v1", "feature"]);

        assert_eq!(only_on_feature(&repository), 0);
    }

    #[test]
    fn that_a_detached_head_holds() {
        let repository = feature_two_ahead();
        let tip = repository.id_of("feature");
        repository.repo().set_head_detached(tip.oid()).unwrap();

        assert_eq!(only_on_feature(&repository), 0);
    }
}
