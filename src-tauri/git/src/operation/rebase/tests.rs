use super::*;
use crate::git_process::on_path;
use crate::operation::conflict_stop::StoppedOperation;
use crate::operation::in_progress::OperationKind;
use crate::test_repo::histories::on_feature_diverged_on_one_file;
use crate::test_repo::{TestRepository, git, git_that_stops, stage};

fn onto_main(repository: &TestRepository) -> Result<Outcome, TrunkError> {
    start(&repository.repo(), &RefName("main".to_owned()), on_path)
}

fn stopped_on_a_conflict() -> TestRepository {
    let repository = on_feature_diverged_on_one_file();
    onto_main(&repository).unwrap();

    repository
}

/// `feature` has two commits over `main`, and git stopped on the first one, which conflicts.
/// The second one writes `text` to `file`.
fn stopped_before_one_that_writes(file: &str, text: &str) -> TestRepository {
    let repository = TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("First on feature")
        .with_file(file, text)
        .with_commit("Second on feature")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .checkout("feature")
        .build();
    onto_main(&repository).unwrap();

    repository
}

/// The same history and the same stop, in a rebase whose list a terminal's user edited with
/// `editor`.
fn stopped_in_a_list_edited_with(editor: &str) -> TestRepository {
    let repository = stopped_before_one_that_writes("other.txt", "other");
    abort(&repository.repo(), on_path).unwrap();
    repository.set_config(&[("core.editor", "false"), ("sequence.editor", editor)]);
    git_that_stops(repository.repo_path(), &["rebase", "--interactive", "main"]);

    repository
}

fn resolve(repository: &TestRepository) {
    stage(&repository.repo(), &[("file.txt", "resolved")]);
}

fn is_rebasing(repository: &TestRepository) -> bool {
    OperationKind::under_way(&repository.repo()) == Some(OperationKind::Rebase)
}

fn stopped_at(repository: &TestRepository) -> String {
    repository.commit_at("REBASE_HEAD").summary
}

/// The stop on the last commit of `feature`, which stays where it was until the rebase ends.
fn stopped_on_the_tip_of_feature(repository: &TestRepository) -> Outcome {
    Outcome::Stopped(ConflictStop {
        operation: StoppedOperation::Rebase,
        commit: repository.id_of("feature"),
    })
}

mod starting_one {
    use super::*;

    #[test]
    fn puts_the_branch_on_top_of_the_other() {
        let repository = TestRepository::builder()
            .with_file("file.txt", "hello")
            .with_commit("Initial commit")
            .with_branch("feature")
            .with_file("main.txt", "main work")
            .with_commit("Main commit")
            .checkout("feature")
            .with_file("feature.txt", "feature work")
            .with_commit("Feature commit")
            .build();

        let ended = onto_main(&repository).unwrap();

        let head = repository.commit_at("HEAD");
        assert_eq!(ended, Outcome::Landed);
        assert!(!is_rebasing(&repository));
        repository.assert_head_at("feature");
        assert_eq!(head.summary, "Feature commit");
        assert_eq!(head.parents, [repository.id_of("main")]);
    }

    #[test]
    fn stops_on_a_conflict() {
        let repository = on_feature_diverged_on_one_file();

        let ended = onto_main(&repository).unwrap();

        assert_eq!(ended, stopped_on_the_tip_of_feature(&repository));
        assert_eq!(stopped_at(&repository), "Feature commit");
    }

    #[test]
    fn stops_on_a_conflict_where_git_gives_no_advice_about_it() {
        let repository = on_feature_diverged_on_one_file();
        repository.set_config(&[("advice.mergeConflict", "false")]);

        onto_main(&repository).unwrap();

        assert_eq!(stopped_at(&repository), "Feature commit");
    }

    #[test]
    fn stops_on_a_conflict_where_the_configuration_has_git_apply_patches() {
        let repository = on_feature_diverged_on_one_file();
        repository.set_config(&[("rebase.backend", "apply")]);

        let ended = onto_main(&repository).unwrap();

        assert_eq!(ended, stopped_on_the_tip_of_feature(&repository));
    }

    /// Git reads options before names, and `--exec` runs what follows it. Whoever writes to
    /// the repository chooses its branch names.
    #[test]
    fn never_takes_the_name_of_a_branch_for_an_option() {
        let repository = TestRepository::builder()
            .with_file("file.txt", "hello")
            .with_commit("Initial commit")
            .with_branch("other")
            .with_file("main.txt", "main")
            .with_commit("Main commit")
            .build();
        let named = "--exec=/bin/false";
        git(
            repository.repo_path(),
            &["update-ref", &format!("refs/heads/{named}"), "other"],
        );

        start(&repository.repo(), &RefName(named.to_owned()), on_path).unwrap();

        assert!(!is_rebasing(&repository));
    }

    #[test]
    fn is_refused_naming_the_untracked_file_in_its_way() {
        let repository = TestRepository::builder()
            .with_file("file.txt", "hello")
            .with_commit("Initial commit")
            .with_branch("feature")
            .with_file("conflict.rs", "theirs")
            .with_commit("Main commit")
            .checkout("feature")
            .with_file("feature.txt", "feature")
            .with_commit("Feature commit")
            .build();
        repository.write("conflict.rs", "mine");

        let refused = onto_main(&repository).unwrap_err();

        assert_eq!(refused.code, Code::RebaseError);
        assert!(refused.message.contains("conflict.rs"), "{refused:?}");
    }

    #[test]
    fn is_refused_over_what_another_writer_staged_first() {
        let repository = on_feature_diverged_on_one_file();
        repository.set_config(&[("rebase.autoStash", "false")]);
        let before = repository.id_of("feature");

        let refused = repository
            .act_while_another_writer_stages("a.txt", || onto_main(&repository))
            .unwrap_err();

        assert_eq!(refused.code, Code::RebaseError);
        assert_eq!(repository.id_of("feature"), before);
        assert_eq!(repository.paths_staged_over_head(), ["a.txt"]);
    }
}

mod continuing_one {
    use super::*;

    #[test]
    fn commits_the_resolution_under_the_message_it_is_given() {
        let repository = stopped_on_a_conflict();
        resolve(&repository);

        let ended = resume(&repository.repo(), Some("Resolved feature"), on_path).unwrap();

        assert_eq!(ended, Outcome::Landed);
        assert!(!is_rebasing(&repository));
        assert_eq!(repository.commit_at("HEAD").message, "Resolved feature\n");
    }

    #[test]
    fn commits_it_under_that_message_where_the_configuration_has_git_apply_patches() {
        let repository = on_feature_diverged_on_one_file();
        repository.set_config(&[("rebase.backend", "apply")]);
        onto_main(&repository).unwrap();
        resolve(&repository);

        resume(&repository.repo(), Some("Resolved feature"), on_path).unwrap();

        assert_eq!(repository.commit_at("HEAD").summary, "Resolved feature");
    }

    /// There is no terminal to run the editor in, so one git started would wait forever.
    #[test]
    fn keeps_the_message_the_commit_had_without_asking_the_users_editor() {
        let repository = stopped_on_a_conflict();
        repository.set_config(&[("core.editor", "false")]);
        resolve(&repository);

        resume(&repository.repo(), None, on_path).unwrap();

        assert!(!is_rebasing(&repository));
        assert_eq!(repository.commit_at("HEAD").summary, "Feature commit");
    }

    #[test]
    fn stops_on_the_next_conflict() {
        let repository = stopped_before_one_that_writes("file.txt", "feature again");
        resolve(&repository);

        let ended = resume(&repository.repo(), None, on_path).unwrap();

        assert_eq!(ended, stopped_on_the_tip_of_feature(&repository));
        assert_eq!(stopped_at(&repository), "Second on feature");
    }

    #[test]
    fn stops_at_a_commit_the_list_says_to_edit() {
        let repository = stopped_in_a_list_edited_with("sed -i.bak '2s/^pick/edit/'");
        resolve(&repository);

        let ended = resume(&repository.repo(), None, on_path).unwrap();

        assert_eq!(ended, stopped_on_the_tip_of_feature(&repository));
    }

    #[test]
    fn stops_at_a_break_in_the_list_after_the_commit_before_it() {
        let repository = stopped_in_a_list_edited_with("echo break >>");
        resolve(&repository);

        let ended = resume(&repository.repo(), None, on_path).unwrap();

        assert!(is_rebasing(&repository));
        assert_eq!(
            ended,
            Outcome::Stopped(ConflictStop {
                operation: StoppedOperation::Rebase,
                commit: repository.id_of("HEAD"),
            })
        );
    }

    #[test]
    fn takes_in_what_another_writer_staged_first() {
        let repository = stopped_on_a_conflict();
        resolve(&repository);

        repository
            .act_while_another_writer_stages("a.txt", || {
                resume(&repository.repo(), Some("Resolved feature"), on_path)
            })
            .unwrap();

        assert_eq!(repository.commit_at("HEAD").message, "Resolved feature\n");
        repository.assert_head_has_file("a.txt");
        assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
    }

    #[test]
    fn is_refused_while_a_file_is_conflicted() {
        let repository = stopped_on_a_conflict();

        let refused = resume(&repository.repo(), None, on_path).unwrap_err();

        assert_eq!(refused.code, Code::UnresolvedConflicts);
        assert_eq!(refused.message, "Resolve all conflicts before continuing");
    }

    #[test]
    fn names_the_untracked_file_in_the_way_of_the_next_commit() {
        let repository = stopped_before_one_that_writes("conflict.rs", "theirs");
        resolve(&repository);
        repository.write("conflict.rs", "mine");

        let refused = resume(&repository.repo(), None, on_path).unwrap_err();

        assert_eq!(refused.code, Code::RebaseError);
        assert!(refused.message.contains("conflict.rs"), "{refused:?}");
    }
}

mod skipping_a_commit {
    use super::*;

    #[test]
    fn stops_on_the_next_conflict() {
        let repository = stopped_before_one_that_writes("file.txt", "feature again");

        let ended = skip(&repository.repo(), on_path).unwrap();

        assert_eq!(ended, stopped_on_the_tip_of_feature(&repository));
        assert_eq!(stopped_at(&repository), "Second on feature");
    }

    /// There is no terminal to run the editor in, so one git started would wait forever.
    #[test]
    fn rewords_the_one_after_it_without_asking_the_users_editor() {
        let repository = stopped_in_a_list_edited_with("sed -i.bak '2s/^pick/reword/'");

        skip(&repository.repo(), on_path).unwrap();

        assert!(!is_rebasing(&repository));
        assert_eq!(
            repository.summaries(2),
            ["Second on feature", "Main commit"]
        );
    }

    #[test]
    fn leaves_no_conflict_where_another_writer_staged_first() {
        let repository = stopped_on_a_conflict();

        repository
            .act_while_another_writer_stages("a.txt", || skip(&repository.repo(), on_path))
            .unwrap();

        assert!(!repository.repo().index().unwrap().has_conflicts());
    }

    #[test]
    fn says_so_where_git_could_not() {
        let repository = stopped_before_one_that_writes("file.txt", "feature again");
        repository.write(".git/index.lock", "");

        let refused = skip(&repository.repo(), on_path).unwrap_err();

        assert_eq!(refused.code, Code::RebaseError);
    }
}

mod aborting_one {
    use super::*;

    #[test]
    fn puts_the_branch_back_where_it_was() {
        let repository = on_feature_diverged_on_one_file();
        let before = repository.id_of("feature");
        onto_main(&repository).unwrap();

        abort(&repository.repo(), on_path).unwrap();

        assert!(!is_rebasing(&repository));
        repository.assert_head_at("feature");
        assert_eq!(repository.id_of("HEAD"), before);
        repository.assert_status_clean();
    }

    #[test]
    fn leaves_no_conflict_where_another_writer_staged_first() {
        let repository = stopped_on_a_conflict();

        repository
            .act_while_another_writer_stages("a.txt", || abort(&repository.repo(), on_path))
            .unwrap();

        assert!(!repository.repo().index().unwrap().has_conflicts());
    }
}

/// Git took the uncommitted change away, and was killed before it wrote the rebase down.
fn killed_before_it_began() -> TestRepository {
    let repository = TestRepository::builder()
        .with_file("notes.txt", "notes")
        .with_commit("Initial commit")
        .with_branch("feature")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .build();
    repository.set_config(&[("rebase.autoStash", "true")]);
    repository.install_hook("pre-rebase", "kill -KILL $PPID");
    repository.write("notes.txt", "uncommitted notes");
    onto_main(&repository).unwrap_err();

    repository
}

mod one_killed_before_it_began {
    use super::*;
    use crate::stash;
    use crate::test_repo::keep_git_files;

    #[test]
    fn is_aborted_with_the_uncommitted_change_back_in_place() {
        let repository = killed_before_it_began();

        abort(&repository.repo(), on_path).unwrap();

        assert!(!is_rebasing(&repository));
        repository.assert_file_content("notes.txt", "uncommitted notes");
        assert_eq!(stash::list(&mut repository.repo()).unwrap(), []);
    }

    #[test]
    fn is_aborted_with_the_change_in_the_stash_list_when_a_newer_edit_is_in_its_place() {
        let repository = killed_before_it_began();
        repository.write("notes.txt", "newer notes");

        let refused = abort(&repository.repo(), on_path).unwrap_err();

        assert_eq!(refused.code, Code::RebaseError);
        assert!(refused.message.contains("stash list"), "{refused:?}");
        assert!(!is_rebasing(&repository));
        repository.assert_file_content("notes.txt", "newer notes");
        let kept = stash::list(&mut repository.repo()).unwrap();
        repository.assert_stash_content(kept[0].oid, "notes.txt", "uncommitted notes");
    }

    #[test]
    fn is_aborted_when_it_took_no_change_away() {
        let repository = on_feature_diverged_on_one_file();
        keep_git_files(
            &repository.repo(),
            &[("rebase-merge/head-name", "refs/heads/feature\n")],
        );

        abort(&repository.repo(), on_path).unwrap();

        assert!(!is_rebasing(&repository));
    }

    /// Git's own skip empties the working tree before it finds that there is no commit to
    /// skip.
    #[test]
    fn keeps_a_newer_edit_when_asked_to_skip() {
        let repository = killed_before_it_began();
        repository.write("feature.txt", "newer work");

        let refused = skip(&repository.repo(), on_path).unwrap_err();

        repository.assert_file_content("feature.txt", "newer work");
        assert_eq!(refused.code, Code::RebaseError);
        assert!(refused.message.contains("Abort"), "{refused:?}");
    }

    #[test]
    fn has_nothing_to_continue() {
        let repository = killed_before_it_began();

        let refused = resume(&repository.repo(), None, on_path).unwrap_err();

        assert_eq!(refused.code, Code::RebaseError);
        assert!(refused.message.contains("Abort"), "{refused:?}");
    }
}
