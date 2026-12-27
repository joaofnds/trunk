mod amendments;
mod messages;
mod staged_changes;

use super::{AmendMessage, NewMessage, amend, create};
use crate::error::Code;
use crate::git_process::on_path;
use crate::test_repo::histories::{TwoCommits, one_commit, two_commits};
use crate::test_repo::{TestRepository, commit_what_is_staged, git, stage};
use messages::{retitled, titled};
use staged_changes::with_a_file_staged;

const TRAILER_HOOK: &str = "printf '\\nHook-Ran: yes\\n' >> \"$1\"";
const REFUSING_HOOK: &str = "echo 'refused by the hook'\nexit 1";

mod a_new_commit {
    use super::*;

    #[test]
    fn holds_what_is_staged_and_follows_the_one_head_was_on() {
        let repository = with_a_file_staged();
        let before = repository.id_of("HEAD");

        create(&repository.repo(), &titled("Add new.txt"), on_path).unwrap();

        let made = repository.commit_at("HEAD");
        assert_eq!(made.message, "Add new.txt\n");
        assert_eq!(made.parents, [before]);
        repository.assert_head_has_file("new.txt");
    }

    #[test]
    fn has_its_body_a_blank_line_below_its_subject() {
        let repository = with_a_file_staged();
        let message = NewMessage {
            subject: "Add new.txt".to_owned(),
            body: Some("It was missing.".to_owned()),
        };

        create(&repository.repo(), &message, on_path).unwrap();

        assert_eq!(
            repository.commit_at("HEAD").message,
            "Add new.txt\n\nIt was missing.\n"
        );
    }

    #[test]
    fn ends_at_its_subject_where_its_body_is_blank_and_git_keeps_messages_as_written() {
        let repository = with_a_file_staged();
        repository.set_config(&[("commit.cleanup", "verbatim")]);
        let message = NewMessage {
            subject: "Add new.txt".to_owned(),
            body: Some(" \n".to_owned()),
        };

        create(&repository.repo(), &message, on_path).unwrap();

        assert_eq!(repository.commit_at("HEAD").message, "Add new.txt\n");
    }

    #[test]
    fn is_the_first_where_the_branch_has_none() {
        let repository = TestRepository::new_empty();
        stage(&repository.repo(), &[("first.txt", "first")]);

        create(&repository.repo(), &titled("Initial commit"), on_path).unwrap();

        let made = repository.commit_at("HEAD");
        assert_eq!(made.message, "Initial commit\n");
        assert_eq!(made.parents, []);
    }

    #[test]
    fn is_by_whom_the_configuration_names() {
        let repository = with_a_file_staged();
        repository.set_config(&[
            ("user.name", "Jane Doe"),
            ("user.email", "jane@example.com"),
        ]);

        create(&repository.repo(), &titled("Add new.txt"), on_path).unwrap();

        let author = repository.commit_at("HEAD").author;
        assert_eq!(
            (author.name.as_str(), author.email.as_str()),
            ("Jane Doe", "jane@example.com")
        );
    }

    #[test]
    fn keeps_its_accents_where_the_repository_stores_commits_in_another_encoding() {
        let repository = with_a_file_staged();
        repository.set_config(&[("i18n.commitEncoding", "ISO-8859-1")]);

        create(&repository.repo(), &titled("Add the café"), on_path).unwrap();

        assert_eq!(repository.commit_at("HEAD").message, "Add the café\n");
    }

    #[test]
    fn is_signed_as_the_configuration_asks() {
        let repository = with_a_file_staged();
        let _keys = repository.sign_with_a_fresh_ssh_key();

        create(&repository.repo(), &titled("Signed"), on_path).unwrap();

        git(repository.repo_path(), &["verify-commit", "HEAD"]);
    }

    #[test]
    fn keeps_the_trailer_a_commit_msg_hook_adds() {
        let repository = with_a_file_staged();
        repository.install_hook("commit-msg", TRAILER_HOOK);

        create(&repository.repo(), &titled("Add new.txt"), on_path).unwrap();

        assert_eq!(
            repository.commit_at("HEAD").message,
            "Add new.txt\n\nHook-Ran: yes\n"
        );
    }

    #[test]
    fn concludes_the_revert_in_progress() {
        let TwoCommits { repository, .. } = two_commits();
        git(
            repository.repo_path(),
            &["revert", "--no-commit", "--no-edit", "HEAD"],
        );

        create(&repository.repo(), &titled("Take it back"), on_path).unwrap();

        assert_eq!(
            repository.repo().state(),
            git2::RepositoryState::Clean,
            "the revert is still in progress"
        );
    }

    #[test]
    fn does_not_wait_for_a_process_its_hook_left_running() {
        let repository = with_a_file_staged();
        let left_running = repository.install_hook_leaving_a_process_running("post-commit");

        let result = create(&repository.repo(), &titled("Add new.txt"), on_path);

        left_running.release();
        result.unwrap();
        assert_eq!(repository.commit_at("HEAD").message, "Add new.txt\n");
    }

    #[test]
    fn leaves_what_another_writer_stages_during_its_hook_for_the_next_one() {
        let repository = with_a_file_staged();

        repository
            .act_while_another_writer_stages_during_the_hook("pre-commit", "a.txt", || {
                create(&repository.repo(), &titled("Add new.txt"), on_path)
            })
            .unwrap();

        assert_eq!(repository.paths_staged_over_head(), ["a.txt"]);
    }

    mod when_git_refuses {
        use super::*;

        #[test]
        fn is_not_made_and_carries_what_the_hook_said() {
            let repository = with_a_file_staged();
            let before = repository.id_of("HEAD");
            repository.install_hook("pre-commit", REFUSING_HOOK);

            let refused = create(&repository.repo(), &titled("Add new.txt"), on_path).unwrap_err();

            assert_eq!(refused.code, Code::CommitError);
            assert_eq!(refused.message, "refused by the hook");
            assert_eq!(repository.id_of("HEAD"), before);
        }

        #[test]
        fn says_a_hook_may_have_refused_it_where_the_hook_said_nothing() {
            let repository = with_a_file_staged();
            repository.install_hook("pre-commit", "exit 1");

            let refused = create(&repository.repo(), &titled("Add new.txt"), on_path).unwrap_err();

            assert_eq!(
                refused.message,
                "git exited with code 1 and printed no reason. A hook may have refused it."
            );
        }

        #[test]
        fn says_there_is_nothing_to_commit_where_nothing_is_staged() {
            let repository = one_commit();

            let refused = create(&repository.repo(), &titled("Nothing"), on_path).unwrap_err();

            assert!(
                refused.message.contains("nothing to commit"),
                "got: {refused:?}"
            );
        }
    }
}

mod an_amended_commit {
    use super::amendments::amend_head;
    use super::*;

    #[test]
    fn takes_the_place_of_the_one_before_under_its_new_message() {
        let TwoCommits {
            repository, first, ..
        } = two_commits();

        amend_head(&repository, &retitled("Reworded"));

        let amended = repository.commit_at("HEAD");
        assert_eq!(amended.message, "Reworded\n");
        assert_eq!(amended.parents, [first]);
    }

    #[test]
    fn keeps_its_message_as_written_where_none_is_given() {
        let repository = one_commit();
        stage(&repository.repo(), &[("first.txt", "first")]);
        let message = NewMessage {
            subject: "line one\nline two".to_owned(),
            body: Some("  indented body\n".to_owned()),
        };
        create(&repository.repo(), &message, on_path).unwrap();

        amend_head(&repository, &AmendMessage::Keep);

        assert_eq!(
            repository.commit_at("HEAD").message,
            "line one\nline two\n\n  indented body\n"
        );
    }

    #[test]
    fn takes_in_what_is_staged_since() {
        let repository = with_a_file_staged();

        amend_head(&repository, &AmendMessage::Keep);

        repository.assert_head_has_file("new.txt");
    }

    #[test]
    fn keeps_who_wrote_it() {
        let repository = one_commit();
        let author = repository.commit_at("HEAD").author;
        repository.set_config(&[("user.name", "Someone Else")]);

        amend_head(&repository, &retitled("Reworded"));

        assert_eq!(repository.commit_at("HEAD").author, author);
    }

    #[test]
    fn is_signed_as_the_configuration_asks() {
        let repository = one_commit();
        let _keys = repository.sign_with_a_fresh_ssh_key();

        amend_head(&repository, &retitled("Signed"));

        git(repository.repo_path(), &["verify-commit", "HEAD"]);
    }

    #[test]
    fn keeps_the_trailer_a_commit_msg_hook_adds() {
        let repository = one_commit();
        repository.install_hook("commit-msg", TRAILER_HOOK);

        amend_head(&repository, &retitled("Reworded"));

        assert_eq!(
            repository.commit_at("HEAD").message,
            "Reworded\n\nHook-Ran: yes\n"
        );
    }

    #[test]
    fn runs_the_post_rewrite_hook() {
        let repository = one_commit();
        repository.install_hook("post-rewrite", "echo \"$1\" > rewritten-by");

        amend_head(&repository, &retitled("Reworded"));

        repository.assert_file_content("rewritten-by", "amend\n");
    }

    #[test]
    fn takes_in_what_another_writer_staged_first() {
        let repository = one_commit();

        repository
            .act_while_another_writer_stages("a.txt", || {
                amend(
                    &repository.repo(),
                    repository.id_of("HEAD"),
                    &AmendMessage::Keep,
                    on_path,
                )
            })
            .unwrap();

        repository.assert_head_has_file("a.txt");
        assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
    }

    mod when_it_is_refused {
        use super::*;

        #[test]
        fn leaves_head_on_the_commit_there_and_carries_what_the_hook_said() {
            let repository = one_commit();
            let before = repository.id_of("HEAD");
            repository.install_hook("pre-commit", REFUSING_HOOK);

            let refused =
                amend(&repository.repo(), before, &retitled("Reworded"), on_path).unwrap_err();

            assert_eq!(refused.code, Code::CommitError);
            assert_eq!(refused.message, "refused by the hook");
            assert_eq!(repository.id_of("HEAD"), before);
        }

        #[test]
        fn leaves_a_head_that_is_not_the_commit_chosen() {
            let TwoCommits {
                repository,
                first,
                second,
            } = two_commits();

            let refused =
                amend(&repository.repo(), first, &retitled("Reworded"), on_path).unwrap_err();

            assert_eq!(refused.code, Code::AmendStale);
            assert_eq!(repository.id_of("HEAD"), second);
        }

        #[test]
        fn leaves_the_commit_another_writer_made_first() {
            let repository = one_commit();
            let chosen = repository.id_of("HEAD");

            let refused = repository
                .act_while_another_writer(
                    |_| (),
                    |repo, ()| commit_what_is_staged(repo),
                    || amend(&repository.repo(), chosen, &retitled("Reworded"), on_path),
                )
                .unwrap_err();

            assert_eq!(refused.code, Code::AmendStale);
            let head = repository.commit_at("HEAD");
            assert_eq!(head.message, "Committed meanwhile");
            assert_eq!(head.parents, [chosen]);
        }

        #[test]
        fn says_the_branch_has_no_commit_rather_than_that_head_moved() {
            let elsewhere = one_commit().id_of("HEAD");

            let refused = amend(
                &TestRepository::new_empty().repo(),
                elsewhere,
                &retitled("Reworded"),
                on_path,
            )
            .unwrap_err();

            assert_eq!(refused.code, Code::GitUnbornBranch);
        }
    }
}
