mod offers;

use std::fs;

use super::super::{CommitToUndo, redo, undo};
use crate::branch;
use crate::error::Code;
use crate::git_process::on_path;
use crate::operation::commit::{self, AmendMessage};
use crate::operation::{cherry_pick, rebase};
use crate::ref_name::RefName;
use crate::test_repo::histories::{TwoCommits, diverged, diverged_on_one_file, two_commits};
use crate::test_repo::stops::{merge_stopped_on_a_conflict, resolve};
use crate::test_repo::{RemoteCommit, TestRepository, git, stage};
use offers::{check_out_feature, commit_a_file, is_offered, offered};

mod is_offered {
    use super::*;

    #[test]
    fn by_the_first_line_of_its_message() {
        let repository = two_commits().repository;
        commit_a_file(&repository, "third.txt");

        assert_eq!(
            offered(&repository),
            Some(CommitToUndo {
                summary: "Add third.txt".to_owned()
            })
        );
    }

    #[test]
    fn for_the_commit_beneath_an_undone_one() {
        let repository = two_commits().repository;
        commit_a_file(&repository, "third.txt");
        commit_a_file(&repository, "fourth.txt");

        undo(&repository.repo(), repository.id_of("HEAD"), on_path).unwrap();

        assert_eq!(
            offered(&repository),
            Some(CommitToUndo {
                summary: "Add third.txt".to_owned()
            })
        );
    }

    #[test]
    fn again_once_a_redo_put_the_commit_back() {
        let TwoCommits {
            repository, second, ..
        } = two_commits();
        let undone = undo(&repository.repo(), second, on_path).unwrap();

        redo(&repository.repo(), undone, on_path).unwrap();

        assert!(is_offered(&repository));
    }

    #[test]
    fn once_the_checked_out_branch_is_renamed() {
        let repository = two_commits().repository;

        branch::rename(&repository.repo(), &"main".parse().unwrap(), "trunk").unwrap();

        assert!(is_offered(&repository));
    }

    #[test]
    fn once_the_checked_out_branch_is_renamed_in_a_terminal() {
        let repository = two_commits().repository;

        git(repository.repo_path(), &["branch", "--move", "trunk"]);

        assert!(is_offered(&repository));
    }

    #[test]
    fn once_a_reset_in_a_terminal_left_head_in_place() {
        let repository = two_commits().repository;
        stage(&repository.repo(), &[("second.txt", "edited")]);

        git(repository.repo_path(), &["reset"]);

        assert!(is_offered(&repository));
    }
}

mod is_not_offered {
    use super::*;

    #[test]
    fn once_a_checkout_moved_head() {
        let repository = diverged();

        check_out_feature(&repository);

        assert!(!is_offered(&repository));
        let refused = undo(&repository.repo(), repository.id_of("HEAD"), on_path).unwrap_err();
        assert_eq!(refused.code, Code::NothingToUndo);
    }

    #[test]
    fn once_a_new_branch_was_checked_out_at_head() {
        let repository = two_commits().repository;

        git(repository.repo_path(), &["switch", "--create", "feature"]);

        assert!(!is_offered(&repository));
    }

    #[test]
    fn for_a_tip_a_checkout_put_there_once_the_commit_after_it_is_undone() {
        let repository = diverged();
        check_out_feature(&repository);
        commit_a_file(&repository, "more.txt");

        undo(&repository.repo(), repository.id_of("HEAD"), on_path).unwrap();

        assert!(!is_offered(&repository));
    }

    #[test]
    fn once_an_amend_rewrote_the_commit() {
        let TwoCommits {
            repository, second, ..
        } = two_commits();
        stage(&repository.repo(), &[("second.txt", "amended")]);

        commit::amend(&repository.repo(), second, &AmendMessage::Keep, on_path).unwrap();

        assert!(!is_offered(&repository));
    }

    #[test]
    fn once_a_pull_moved_head() {
        let repository = TestRepository::builder()
            .with_file("file.txt", "hello")
            .with_commit("Initial commit")
            .with_remote("origin")
            .with_pushed("origin", "main")
            .with_tracking("origin", "main")
            .with_remote_commit(RemoteCommit {
                remote: "origin".into(),
                branch: "main".into(),
                path: "upstream.txt".into(),
                content: "theirs".into(),
                message: "Remote commit".into(),
            })
            .build();

        git(repository.repo_path(), &["pull", "--ff-only"]);

        assert_eq!(repository.commit_at("HEAD").summary, "Remote commit");
        assert!(!is_offered(&repository));
    }

    #[test]
    fn once_a_cherry_pick_moved_head() {
        let repository = diverged();

        cherry_pick::start(&repository.repo(), repository.id_of("feature"), on_path).unwrap();

        assert!(!is_offered(&repository));
    }

    #[test]
    fn once_a_rebase_moved_head() {
        let repository = diverged();

        rebase::start(&repository.repo(), &RefName("feature".to_owned()), on_path).unwrap();

        assert!(!is_offered(&repository));
    }

    #[test]
    fn once_a_reset_in_a_terminal_moved_head() {
        let repository = two_commits().repository;
        commit_a_file(&repository, "third.txt");

        git(repository.repo_path(), &["reset", "--hard", "HEAD~1"]);

        assert!(!is_offered(&repository));
    }

    #[test]
    fn while_a_merge_waits_on_its_conflicts() {
        let repository = merge_stopped_on_a_conflict();
        let head = repository.id_of("HEAD");

        let refused = undo(&repository.repo(), head, on_path).unwrap_err();

        assert!(!is_offered(&repository));
        assert_eq!(refused.code, Code::OpInProgressLocal);
    }

    #[test]
    fn while_a_cherry_pick_whose_conflicts_are_resolved_waits_to_be_committed() {
        let repository = diverged_on_one_file();
        cherry_pick::start(&repository.repo(), repository.id_of("feature"), on_path).unwrap();
        resolve(&repository);
        let head = repository.id_of("HEAD");

        let refused = undo(&repository.repo(), head, on_path).unwrap_err();

        assert!(!is_offered(&repository));
        assert_eq!(refused.code, Code::OpInProgressLocal);
        assert_eq!(repository.id_of("HEAD"), head);
    }

    #[test]
    fn where_the_repository_keeps_no_log_of_head() {
        let repository = two_commits().repository;
        repository.set_config(&[("core.logAllRefUpdates", "false")]);
        fs::remove_dir_all(repository.repo().path().join("logs")).unwrap();

        commit_a_file(&repository, "third.txt");

        assert!(!is_offered(&repository));
    }
}
