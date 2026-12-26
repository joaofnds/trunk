mod cherry_picks;
mod reverts;

use std::fs;

use git2::RepositoryState;

use super::*;
use crate::git_process::on_path;
use crate::test_repo::stops::resolve;
use crate::test_repo::{TestRepository, git, git_that_stops, stage, unstage_everything};

const MESSAGE: &str = "#12 pick the change\n\n# Why\nit is ready\n";

mod a_cherry_pick {
    use super::cherry_picks::{conclude_pick, resolve_back_to_head, stopped_pick};
    use super::*;

    #[test]
    fn commits_the_resolution_under_the_message_as_it_was_written() {
        let repository = stopped_pick();
        resolve(&repository);

        let conclusion = conclude_pick(&repository, Some(MESSAGE)).unwrap();

        assert_eq!(conclusion, Conclusion::Committed);
        assert_eq!(repository.repo().state(), RepositoryState::Clean);
        assert_eq!(repository.commit_at("HEAD").message, MESSAGE);
    }

    #[test]
    fn asks_for_a_message_before_it_commits_a_resolution() {
        let repository = stopped_pick();
        resolve(&repository);

        let conclusion = conclude_pick(&repository, None).unwrap();

        assert_eq!(conclusion, Conclusion::NeedsMessage);
        assert_eq!(repository.repo().state(), RepositoryState::CherryPick);
    }

    #[test]
    fn ends_without_a_commit_where_the_resolution_is_what_head_has() {
        let repository = stopped_pick();
        let before = repository.id_of("HEAD");
        resolve_back_to_head(&repository);
        repository.write("notes.txt", "kept");

        let conclusion = conclude_pick(&repository, None).unwrap();

        assert_eq!(conclusion, Conclusion::Skipped);
        assert_eq!(repository.repo().state(), RepositoryState::Clean);
        assert_eq!(repository.id_of("HEAD"), before);
        repository.assert_file_content("notes.txt", "kept");
    }

    #[test]
    fn says_a_hook_may_have_refused_it_where_the_hook_said_nothing() {
        let repository = stopped_pick();
        resolve(&repository);
        repository.install_hook("pre-commit", "exit 1");

        let refused = conclude_pick(&repository, Some(MESSAGE)).unwrap_err();

        assert_eq!(refused.code, Code::CherryPickError);
        assert_eq!(
            refused.message,
            "git exited with code 1 and printed no reason. A hook may have refused it."
        );
    }

    #[test]
    fn takes_in_what_another_writer_staged_first() {
        let repository = stopped_pick();
        resolve(&repository);

        repository
            .act_while_another_writer_stages("a.txt", || conclude_pick(&repository, Some(MESSAGE)))
            .unwrap();

        repository.assert_head_has_file("a.txt");
        assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
    }

    mod of_several_commits {
        use super::super::cherry_picks::{stopped_at, stopped_before_one_that_writes};
        use super::*;

        #[test]
        fn commits_the_resolution_and_applies_the_rest() {
            let repository = stopped_before_one_that_writes("other.txt", "other");
            resolve(&repository);

            let conclusion = conclude_pick(&repository, Some("Resolved")).unwrap();

            assert_eq!(conclusion, Conclusion::Committed);
            assert_eq!(repository.repo().state(), RepositoryState::Clean);
            assert_eq!(
                repository.summaries(3),
                ["Second on feature", "Resolved", "Main commit"]
            );
        }

        #[test]
        fn skips_a_resolution_that_is_what_head_has_and_applies_the_rest() {
            let repository = stopped_before_one_that_writes("other.txt", "other");
            resolve_back_to_head(&repository);

            let conclusion = conclude_pick(&repository, None).unwrap();

            assert_eq!(conclusion, Conclusion::Skipped);
            assert_eq!(repository.repo().state(), RepositoryState::Clean);
            assert_eq!(
                repository.summaries(2),
                ["Second on feature", "Main commit"]
            );
        }

        #[test]
        fn stops_on_the_next_commit_where_the_one_it_skipped_was_needed() {
            let repository = stopped_before_one_that_writes("file.txt", "feature again");
            resolve_back_to_head(&repository);

            let conclusion = conclude_pick(&repository, None).unwrap();

            assert_eq!(conclusion, stopped_at(repository.id_of("feature")));
            assert_eq!(repository.summaries(1), ["Main commit"]);
        }

        #[test]
        fn stops_on_the_next_commit_that_conflicts() {
            let repository = stopped_before_one_that_writes("file.txt", "feature again");
            resolve(&repository);

            let conclusion = conclude_pick(&repository, Some("Resolved")).unwrap();

            assert_eq!(conclusion, stopped_at(repository.id_of("feature")));
            assert_eq!(repository.summaries(1), ["Resolved"]);
            assert_eq!(
                repository.id_of("CHERRY_PICK_HEAD"),
                repository.id_of("feature")
            );
        }
    }

    mod on_a_branch_with_no_commit {
        use super::super::cherry_picks::stopped_with_no_commit_yet;
        use super::*;

        #[test]
        fn commits_the_resolution_as_the_first_commit() {
            let repository = stopped_with_no_commit_yet();
            resolve(&repository);

            let conclusion = conclude_pick(&repository, Some("Resolved")).unwrap();

            assert_eq!(conclusion, Conclusion::Committed);
            assert_eq!(repository.summaries(2), ["Resolved"]);
        }

        #[test]
        fn ends_without_a_commit_where_the_resolution_leaves_no_file() {
            let repository = stopped_with_no_commit_yet();
            fs::remove_file(repository.repo_path().join("file.txt")).unwrap();
            git(repository.repo_path(), &["rm", "--cached", "file.txt"]);

            let conclusion = conclude_pick(&repository, None).unwrap();

            assert_eq!(conclusion, Conclusion::Skipped);
            assert_eq!(repository.repo().state(), RepositoryState::Clean);
        }
    }

    mod ended_elsewhere {
        use super::super::cherry_picks::with_a_file_staged_since;
        use super::*;

        #[test]
        fn commits_none_of_what_is_staged() {
            let repository = with_a_file_staged_since();

            let refused = conclude_pick(&repository, Some(MESSAGE)).unwrap_err();

            assert_eq!(refused.code, Code::CherryPickError);
            assert_eq!(
                refused.message,
                "The cherry-pick has already ended, so nothing was committed."
            );
            assert_eq!(repository.summaries(1), ["Main commit"]);
        }

        #[test]
        fn asks_for_no_message() {
            let repository = with_a_file_staged_since();

            let refused = Sequencer::CherryPick
                .needs_message(&repository.repo())
                .unwrap_err();

            assert_eq!(refused.code, Code::CherryPickError);
        }
    }

    mod aborted {
        use super::*;

        #[test]
        fn gives_the_branch_its_files_back() {
            let repository = stopped_pick();

            Sequencer::CherryPick
                .abort(&repository.repo(), on_path)
                .unwrap();

            assert_eq!(repository.repo().state(), RepositoryState::Clean);
            repository.assert_file_content("file.txt", "main content");
            repository.assert_status_clean();
        }

        #[test]
        fn leaves_no_conflict_where_another_writer_staged_first() {
            let repository = stopped_pick();

            repository
                .act_while_another_writer_stages("a.txt", || {
                    Sequencer::CherryPick.abort(&repository.repo(), on_path)
                })
                .unwrap();

            assert!(!repository.repo().index().unwrap().has_conflicts());
        }
    }
}

mod a_revert {
    use super::reverts::{conclude_revert, waiting_for_its_message};
    use super::*;

    #[test]
    fn commits_under_the_message_as_it_was_written() {
        let repository = waiting_for_its_message();

        let conclusion = conclude_revert(&repository, Some(MESSAGE)).unwrap();

        assert_eq!(conclusion, Conclusion::Committed);
        assert_eq!(repository.repo().state(), RepositoryState::Clean);
        assert_eq!(repository.commit_at("HEAD").message, MESSAGE);
        assert!(!repository.repo_path().join("second.txt").exists());
    }

    #[test]
    fn ends_without_a_commit_where_its_changes_were_unstaged() {
        let repository = waiting_for_its_message();
        let before = repository.id_of("HEAD");
        unstage_everything(&repository.repo());

        let conclusion = conclude_revert(&repository, None).unwrap();

        assert_eq!(conclusion, Conclusion::Skipped);
        assert_eq!(repository.repo().state(), RepositoryState::Clean);
        assert_eq!(repository.id_of("HEAD"), before);
    }

    #[test]
    fn takes_in_what_another_writer_staged_first() {
        let repository = waiting_for_its_message();

        repository
            .act_while_another_writer_stages("a.txt", || {
                conclude_revert(&repository, Some(MESSAGE))
            })
            .unwrap();

        repository.assert_head_has_file("a.txt");
        assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
    }

    #[test]
    fn says_it_has_ended_where_it_was_ended_elsewhere() {
        let repository = waiting_for_its_message();
        Sequencer::Revert
            .abort(&repository.repo(), on_path)
            .unwrap();

        let refused = conclude_revert(&repository, Some(MESSAGE)).unwrap_err();

        assert_eq!(refused.code, Code::RevertError);
        assert_eq!(
            refused.message,
            "The revert has already ended, so nothing was committed."
        );
    }

    /// A sequence started with `--edit` opens an editor for each later commit, and there is
    /// no terminal to run one in.
    #[test]
    fn of_several_commits_skips_one_and_undoes_the_rest_without_the_users_editor() {
        let repository = TestRepository::builder()
            .with_file("file.txt", "hello")
            .with_commit("Initial commit")
            .with_file("file.txt", "changed")
            .with_commit("Change file.txt")
            .with_file("other.txt", "other")
            .with_commit("Add other.txt")
            .with_file("file.txt", "changed again")
            .with_commit("Change file.txt again")
            .build();
        repository.set_config(&[("core.editor", "true")]);
        git_that_stops(
            repository.repo_path(),
            &["revert", "--edit", "HEAD~2", "HEAD~1"],
        );
        repository.set_config(&[("core.editor", "false")]);
        stage(&repository.repo(), &[("file.txt", "changed again")]);

        let conclusion = conclude_revert(&repository, None).unwrap();

        assert_eq!(conclusion, Conclusion::Skipped);
        assert_eq!(repository.repo().state(), RepositoryState::Clean);
        assert_eq!(repository.summaries(1), ["Revert \"Add other.txt\""]);
        assert!(!repository.repo_path().join("other.txt").exists());
    }

    mod aborted {
        use super::*;

        #[test]
        fn gives_the_branch_its_files_back() {
            let repository = waiting_for_its_message();

            Sequencer::Revert
                .abort(&repository.repo(), on_path)
                .unwrap();

            assert_eq!(repository.repo().state(), RepositoryState::Clean);
            repository.assert_file_content("second.txt", "world");
            repository.assert_status_clean();
        }

        #[test]
        fn leaves_nothing_staged_where_another_writer_staged_first() {
            let repository = waiting_for_its_message();

            repository
                .act_while_another_writer_stages("a.txt", || {
                    Sequencer::Revert.abort(&repository.repo(), on_path)
                })
                .unwrap();

            assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
        }
    }
}
