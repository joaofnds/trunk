mod fixtures;

use fixtures::{detached_two_ahead, left_for, left_for_a_ref, only_on_feature};

use super::commits_only_on;
use crate::error::Code;
use crate::test_repo::histories::{feature_ahead, feature_two_ahead, one_commit};
#[cfg(unix)]
use crate::test_repo::interrupted::stop_rebasing_to_edit;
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

mod leaving_a_detached_head {
    use super::*;

    #[test]
    fn leaves_the_commits_no_ref_holds() {
        assert_eq!(left_for_a_ref(&detached_two_ahead()), 2);
    }

    #[test]
    fn for_one_of_its_own_commits_leaves_those_past_it() {
        let repository = detached_two_ahead();

        assert_eq!(left_for(&repository, repository.id_of("HEAD~1")), 1);
    }

    #[test]
    fn for_the_commit_it_is_on_leaves_none() {
        let repository = detached_two_ahead();

        assert_eq!(left_for(&repository, repository.id_of("HEAD")), 0);
    }

    #[test]
    fn leaves_none_that_a_tag_holds() {
        let repository = detached_two_ahead();
        git(repository.repo_path(), &["tag", "v1"]);

        assert_eq!(left_for_a_ref(&repository), 0);
    }

    #[test]
    fn during_a_bisect_leaves_them_too() {
        let repository = detached_two_ahead();
        git(repository.repo_path(), &["bisect", "start"]);

        assert_eq!(left_for_a_ref(&repository), 2);
    }

    #[test]
    #[cfg(unix)]
    fn during_a_rebase_leaves_none_since_git_refuses_to_switch() {
        let repository = detached_two_ahead();
        stop_rebasing_to_edit(repository.repo_path(), &["HEAD~1"]);

        assert_eq!(left_for_a_ref(&repository), 0);
    }
}

mod leaving_a_branch {
    use super::*;

    #[test]
    fn leaves_none_since_the_branch_keeps_them() {
        let repository = feature_two_ahead();
        git(repository.repo_path(), &["switch", "feature"]);

        assert_eq!(left_for_a_ref(&repository), 0);
    }

    #[test]
    fn with_no_commit_leaves_none() {
        let repository = one_commit();
        git(repository.repo_path(), &["switch", "--orphan", "empty"]);

        assert_eq!(left_for_a_ref(&repository), 0);
    }
}
