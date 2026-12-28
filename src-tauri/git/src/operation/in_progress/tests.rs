mod git_files;
mod merges;
mod rebases;
mod single_commits;

use git2::BranchType;

use super::*;
use crate::error::Code;
use crate::test_repo::histories::one_commit;
use crate::test_repo::{fixture, keep_an_unreadable_git_file, keep_git_files};

#[test]
fn a_repository_at_rest_has_nothing_under_way() {
    let operation = Operation::under_way(&one_commit().repo()).unwrap();

    assert_eq!(operation, None);
}

mod an_operation_started_in_a_terminal {
    use super::git_files::assert_reads_as;
    use super::*;

    #[test]
    fn is_a_bisect() {
        assert_reads_as("BISECT_LOG", &Operation::Bisect);
    }

    #[test]
    fn is_a_mailbox_of_patches_being_applied() {
        assert_reads_as("rebase-apply/applying", &Operation::ApplyMailbox);
    }

    #[test]
    fn is_a_rebase_as_git_status_says_where_git_left_no_word_on_who_applies_the_patch() {
        let unnamed = Operation::Rebase {
            branch: None,
            onto: None,
            commit: None,
            progress: None,
            message: None,
        };

        assert_reads_as("rebase-apply/patch", &unnamed);
    }
}

mod a_merge {
    use super::merges::{into_main, stopped_with_message};
    use super::*;

    #[test]
    fn goes_by_the_branch_its_message_names() {
        let repository = stopped_with_message("Merge branch 'topic'\n");

        let operation = Operation::under_way(&repository.repo()).unwrap();

        assert_eq!(operation, Some(into_main(Some("topic"))));
    }

    #[test]
    fn goes_by_the_branch_its_message_names_before_the_one_it_goes_into() {
        let repository = stopped_with_message("Merge branch 'topic' into devel\n");

        let operation = Operation::under_way(&repository.repo()).unwrap();

        assert_eq!(operation, Some(into_main(Some("topic"))));
    }

    #[test]
    fn goes_by_the_name_a_fetched_branch_has_where_it_came_from() {
        let repository = stopped_with_message(
            "Merge branch 'topic' of https://example.invalid/remote into main\n",
        );

        let operation = Operation::under_way(&repository.repo()).unwrap();

        assert_eq!(operation, Some(into_main(Some("topic"))));
    }

    #[test]
    fn goes_by_the_remote_tracking_branch_its_message_names() {
        let repository = stopped_with_message("Merge remote-tracking branch 'origin/topic'\n");

        let operation = Operation::under_way(&repository.repo()).unwrap();

        assert_eq!(operation, Some(into_main(Some("origin/topic"))));
    }

    #[test]
    fn goes_by_the_tag_its_message_names() {
        let repository = stopped_with_message("Merge tag 'v1'\n");

        let operation = Operation::under_way(&repository.repo()).unwrap();

        assert_eq!(operation, Some(into_main(Some("v1"))));
    }

    mod whose_message_names_no_branch {
        use super::*;

        #[test]
        fn goes_by_the_branch_at_the_commit_it_merges() {
            let repository = stopped_with_message("Bring in the feature work\n");

            let operation = Operation::under_way(&repository.repo()).unwrap();

            assert_eq!(operation, Some(into_main(Some("feature"))));
        }

        #[test]
        fn has_no_name_where_no_branch_is_at_that_commit() {
            let repository = stopped_with_message("Merge commit 'abc1234'\n");
            let repo = repository.repo();
            let mut feature = repo.find_branch("feature", BranchType::Local).unwrap();
            feature.delete().unwrap();

            let operation = Operation::under_way(&repo).unwrap();

            assert_eq!(operation, Some(into_main(None)));
        }

        #[test]
        fn has_no_name_where_several_branches_are_at_that_commit() {
            let repository = stopped_with_message("Merge commit 'abc1234'\n");
            let repo = repository.repo();
            let merged = repo.find_commit(repository.id_of("feature").oid()).unwrap();
            repo.branch("release", &merged, false).unwrap();

            let operation = Operation::under_way(&repo).unwrap();

            assert_eq!(operation, Some(into_main(None)));
        }
    }

    #[test]
    fn is_not_reported_without_a_source_when_its_message_will_not_read() {
        let (_dir, repo) = fixture();
        keep_git_files(&repo, &[("MERGE_HEAD", "")]);
        keep_an_unreadable_git_file(&repo, "MERGE_MSG");

        let refused = Operation::under_way(&repo).unwrap_err();

        assert_eq!(refused.code, Code::IoError);
    }
}

mod an_operation_on_one_commit {
    use super::single_commits::assert_on_the_second_commit;
    use super::*;

    #[test]
    fn names_the_commit_a_cherry_pick_applies() {
        assert_on_the_second_commit("CHERRY_PICK_HEAD", |commit| Operation::CherryPick {
            commit,
        });
    }

    #[test]
    fn names_the_commit_a_revert_undoes() {
        assert_on_the_second_commit("REVERT_HEAD", |commit| Operation::Revert { commit });
    }
}

#[cfg(unix)]
mod a_rebase {
    use super::rebases::{
        commit_left_to_apply, of_feature, onto_commit, onto_main, paused_by_a_list_edited_with,
        stop_on_main, stopped_in_a_list_edited_with,
    };
    use super::*;
    use crate::test_repo::git;
    use crate::test_repo::histories::on_feature_diverged_on_one_file;

    #[test]
    fn names_its_branch_the_one_it_goes_onto_and_the_commit_it_is_at() {
        let repository = on_feature_diverged_on_one_file();
        stop_on_main(&repository);

        let operation = Operation::under_way(&repository.repo()).unwrap();

        assert_eq!(
            operation,
            Some(of_feature(&repository, onto_main(&repository)))
        );
    }

    #[test]
    fn is_told_the_same_where_the_configuration_has_git_apply_patches() {
        let repository = on_feature_diverged_on_one_file();
        repository.set_config(&[("rebase.backend", "apply")]);
        stop_on_main(&repository);

        let operation = Operation::under_way(&repository.repo()).unwrap();

        assert_eq!(
            operation,
            Some(of_feature(&repository, onto_main(&repository)))
        );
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

        let operation = Operation::under_way(&repository.repo()).unwrap();

        assert_eq!(operation, Some(of_feature(&repository, onto_commit(onto))));
    }

    #[test]
    fn names_only_the_commit_it_goes_onto_where_several_branches_are_there() {
        let repository = on_feature_diverged_on_one_file();
        git(repository.repo_path(), &["branch", "hotfix", "main"]);
        stop_on_main(&repository);

        let operation = Operation::under_way(&repository.repo()).unwrap();

        assert_eq!(
            operation,
            Some(of_feature(
                &repository,
                onto_commit(repository.id_of("main"))
            ))
        );
    }

    #[test]
    fn names_the_commit_a_squash_was_adding_rather_than_the_one_it_adds_to() {
        let repository = stopped_in_a_list_edited_with("sed -i.bak '2s/^pick/squash/'");

        assert_eq!(
            commit_left_to_apply(&repository),
            Some(OperationCommit {
                oid: repository.id_of("feature"),
                summary: "Second on feature".to_owned(),
            })
        );
    }

    #[test]
    fn has_no_commit_left_to_apply_where_the_one_its_list_says_to_edit_is_in_already() {
        let repository = paused_by_a_list_edited_with("sed -i.bak '1s/^pick/edit/'");

        assert_eq!(commit_left_to_apply(&repository), None);
    }

    #[test]
    fn has_no_commit_left_to_apply_at_a_break_in_its_list() {
        let repository = paused_by_a_list_edited_with("echo break >");

        assert_eq!(commit_left_to_apply(&repository), None);
    }

    #[test]
    fn has_no_commit_left_to_apply_where_git_put_the_one_it_could_not_start_back_in_its_list() {
        let repository =
            stopped_in_a_list_edited_with("sed -i.bak '1s/^/exec echo mine > other.txt\\n/'");

        assert_eq!(commit_left_to_apply(&repository), None);
    }
}

#[test]
fn a_rebase_is_not_reported_without_its_branch_when_that_will_not_read() {
    let (_dir, repo) = fixture();
    keep_an_unreadable_git_file(&repo, "rebase-merge/head-name");

    let refused = Operation::under_way(&repo).unwrap_err();

    assert_eq!(refused.code, Code::IoError);
}
