use super::*;
use crate::git_process::on_path;
use crate::operation::in_progress::OperationKind;
use crate::test_repo::histories::on_feature_diverged_on_one_file;
use crate::test_repo::{TestRepository, git, git_that_stops, stage};

fn onto_main(repository: &TestRepository) -> Result<(), TrunkError> {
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

fn resolve(repository: &TestRepository) {
    stage(&repository.repo(), &[("file.txt", "resolved")]);
}

fn is_rebasing(repository: &TestRepository) -> bool {
    OperationKind::under_way(&repository.repo()) == Some(OperationKind::Rebase)
}

fn stopped_at(repository: &TestRepository) -> String {
    repository.commit_at("REBASE_HEAD").summary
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

        onto_main(&repository).unwrap();

        let head = repository.commit_at("HEAD");
        assert!(!is_rebasing(&repository));
        repository.assert_head_at("feature");
        assert_eq!(head.summary, "Feature commit");
        assert_eq!(head.parents, [repository.id_of("main")]);
    }

    #[test]
    fn stops_on_a_conflict() {
        let repository = on_feature_diverged_on_one_file();

        onto_main(&repository).unwrap();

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

        onto_main(&repository).unwrap();

        assert_eq!(stopped_at(&repository), "Feature commit");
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

        resume(&repository.repo(), Some("Resolved feature"), on_path).unwrap();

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

        resume(&repository.repo(), None, on_path).unwrap();

        assert_eq!(stopped_at(&repository), "Second on feature");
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

        skip(&repository.repo(), on_path).unwrap();

        assert_eq!(stopped_at(&repository), "Second on feature");
    }

    /// There is no terminal to run the editor in, so one git started would wait forever.
    #[test]
    fn rewords_the_one_after_it_without_asking_the_users_editor() {
        let repository = stopped_before_one_that_writes("other.txt", "other");
        abort(&repository.repo(), on_path).unwrap();
        repository.set_config(&[
            ("core.editor", "false"),
            ("sequence.editor", "sed -i.bak '2s/^pick/reword/'"),
        ]);
        git_that_stops(repository.repo_path(), &["rebase", "--interactive", "main"]);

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
