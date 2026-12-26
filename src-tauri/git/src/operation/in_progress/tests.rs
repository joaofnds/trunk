use git2::BranchType;

use super::*;
use crate::error::Code;
use crate::test_repo::histories::{TwoCommits, one_commit, two_commits};
use crate::test_repo::{TestRepository, fixture, keep_an_unreadable_git_file, keep_git_files};

#[test]
fn a_repository_at_rest_has_nothing_under_way() {
    let info = OperationInfo::read(&one_commit().repo()).unwrap();

    assert_eq!(
        info,
        OperationInfo {
            op_type: OperationType::None,
            source_branch: None,
            target_branch: None,
            onto_oid: None,
            progress: None,
            rebase_message: None,
            commit: None,
        }
    );
}

mod a_merge {
    use super::*;

    fn stopped_with_message(message: &str) -> TestRepository {
        let repository = TestRepository::builder()
            .with_a_conflict_over("file.txt")
            .build();
        keep_git_files(&repository.repo(), &[("MERGE_MSG", message)]);

        repository
    }

    fn into_main(source_branch: Option<&str>) -> OperationInfo {
        OperationInfo {
            op_type: OperationType::Merge,
            source_branch: source_branch.map(str::to_owned),
            target_branch: Some("main".to_owned()),
            onto_oid: None,
            progress: None,
            rebase_message: None,
            commit: None,
        }
    }

    #[test]
    fn goes_by_the_branch_its_message_names() {
        let repository = stopped_with_message("Merge branch 'topic'\n");

        let info = OperationInfo::read(&repository.repo()).unwrap();

        assert_eq!(info, into_main(Some("topic")));
    }

    #[test]
    fn goes_by_the_branch_its_message_names_before_the_one_it_goes_into() {
        let repository = stopped_with_message("Merge branch 'topic' into devel\n");

        let info = OperationInfo::read(&repository.repo()).unwrap();

        assert_eq!(info, into_main(Some("topic")));
    }

    #[test]
    fn goes_by_the_name_a_fetched_branch_has_where_it_came_from() {
        let repository = stopped_with_message(
            "Merge branch 'topic' of https://example.invalid/remote into main\n",
        );

        let info = OperationInfo::read(&repository.repo()).unwrap();

        assert_eq!(info, into_main(Some("topic")));
    }

    #[test]
    fn goes_by_the_remote_tracking_branch_its_message_names() {
        let repository = stopped_with_message("Merge remote-tracking branch 'origin/topic'\n");

        let info = OperationInfo::read(&repository.repo()).unwrap();

        assert_eq!(info, into_main(Some("origin/topic")));
    }

    #[test]
    fn goes_by_the_tag_its_message_names() {
        let repository = stopped_with_message("Merge tag 'v1'\n");

        let info = OperationInfo::read(&repository.repo()).unwrap();

        assert_eq!(info, into_main(Some("v1")));
    }

    mod whose_message_names_no_branch {
        use super::*;

        #[test]
        fn goes_by_the_branch_at_the_commit_it_merges() {
            let repository = stopped_with_message("Bring in the feature work\n");

            let info = OperationInfo::read(&repository.repo()).unwrap();

            assert_eq!(info, into_main(Some("feature")));
        }

        #[test]
        fn has_no_name_where_no_branch_is_at_that_commit() {
            let repository = stopped_with_message("Merge commit 'abc1234'\n");
            let repo = repository.repo();
            let mut feature = repo.find_branch("feature", BranchType::Local).unwrap();
            feature.delete().unwrap();

            let info = OperationInfo::read(&repo).unwrap();

            assert_eq!(info, into_main(None));
        }

        #[test]
        fn has_no_name_where_several_branches_are_at_that_commit() {
            let repository = stopped_with_message("Merge commit 'abc1234'\n");
            let repo = repository.repo();
            let merged = repo.find_commit(repository.id_of("feature").oid()).unwrap();
            repo.branch("release", &merged, false).unwrap();

            let info = OperationInfo::read(&repo).unwrap();

            assert_eq!(info, into_main(None));
        }
    }

    #[test]
    fn is_not_reported_without_a_source_when_its_message_will_not_read() {
        let (_dir, repo) = fixture();
        keep_git_files(&repo, &[("MERGE_HEAD", "")]);
        keep_an_unreadable_git_file(&repo, "MERGE_MSG");

        let refused = OperationInfo::read(&repo).unwrap_err();

        assert_eq!(refused.code, Code::IoError);
    }
}

mod an_operation_on_one_commit {
    use super::*;

    fn on_the_second_commit(head: &str, op_type: OperationType) {
        let TwoCommits {
            repository, second, ..
        } = two_commits();
        keep_git_files(&repository.repo(), &[(head, &format!("{second}\n"))]);

        let info = OperationInfo::read(&repository.repo()).unwrap();

        assert_eq!(
            info,
            OperationInfo {
                op_type,
                source_branch: None,
                target_branch: None,
                onto_oid: None,
                progress: None,
                rebase_message: None,
                commit: Some(OperationCommit {
                    oid: second,
                    summary: "Second commit".to_owned(),
                }),
            }
        );
    }

    #[test]
    fn names_the_commit_a_cherry_pick_applies() {
        on_the_second_commit("CHERRY_PICK_HEAD", OperationType::CherryPick);
    }

    #[test]
    fn names_the_commit_a_revert_undoes() {
        on_the_second_commit("REVERT_HEAD", OperationType::Revert);
    }
}

#[cfg(unix)]
mod a_rebase {
    use super::*;
    use crate::git_process::on_path;
    use crate::operation::rebase;
    use crate::ref_name::RefName;
    use crate::test_repo::git;
    use crate::test_repo::histories::on_feature_diverged_on_one_file;

    fn stop_on_main(repository: &TestRepository) {
        let main = RefName("main".to_owned());

        rebase::start(&repository.repo(), &main, on_path).unwrap();
    }

    fn of_feature(target_branch: Option<&str>, onto_oid: CommitId) -> OperationInfo {
        OperationInfo {
            op_type: OperationType::Rebase,
            source_branch: Some("feature".to_owned()),
            target_branch: target_branch.map(str::to_owned),
            onto_oid: Some(onto_oid),
            progress: Some("1/1".to_owned()),
            rebase_message: Some("Feature commit".to_owned()),
            commit: None,
        }
    }

    #[test]
    fn names_its_branch_the_one_it_goes_onto_and_the_commit_it_is_at() {
        let repository = on_feature_diverged_on_one_file();
        stop_on_main(&repository);

        let info = OperationInfo::read(&repository.repo()).unwrap();

        assert_eq!(info, of_feature(Some("main"), repository.id_of("main")));
    }

    #[test]
    fn is_told_the_same_where_the_configuration_has_git_apply_patches() {
        let repository = on_feature_diverged_on_one_file();
        repository.set_config(&[("rebase.backend", "apply")]);
        stop_on_main(&repository);

        let info = OperationInfo::read(&repository.repo()).unwrap();

        assert_eq!(info, of_feature(Some("main"), repository.id_of("main")));
    }

    #[test]
    fn names_only_the_commit_it_goes_onto_where_no_branch_is_there_any_more() {
        let repository = on_feature_diverged_on_one_file();
        let onto = repository.id_of("main");
        stop_on_main(&repository);
        git(
            repository.repo_path(),
            &["branch", "--force", "main", "main~1"],
        );

        let info = OperationInfo::read(&repository.repo()).unwrap();

        assert_eq!(info, of_feature(None, onto));
    }

    #[test]
    fn names_only_the_commit_it_goes_onto_where_several_branches_are_there() {
        let repository = on_feature_diverged_on_one_file();
        git(repository.repo_path(), &["branch", "hotfix", "main"]);
        stop_on_main(&repository);

        let info = OperationInfo::read(&repository.repo()).unwrap();

        assert_eq!(info, of_feature(None, repository.id_of("main")));
    }
}

#[test]
fn a_rebase_is_not_reported_without_its_branch_when_that_will_not_read() {
    let (_dir, repo) = fixture();
    keep_an_unreadable_git_file(&repo, "rebase-merge/head-name");

    let refused = OperationInfo::read(&repo).unwrap_err();

    assert_eq!(refused.code, Code::IoError);
}
