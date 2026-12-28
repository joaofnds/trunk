mod begun_merges;

use serde_json::json;

use super::*;
use crate::git_process::on_path;
use crate::operation::heads::merge_heads;
use crate::test_repo::histories::{diverged, diverged_on_one_file, feature_ahead, one_commit};
use crate::test_repo::stops::merge_stopped_on_a_conflict;
use crate::test_repo::{TestRepository, git, stage};
use begun_merges::{begin, ready, stopped_on};

mod starting_one {
    use super::*;

    #[test]
    fn moves_head_to_a_branch_that_is_strictly_ahead() {
        let repository = feature_ahead();

        let begun = begin(&repository, "feature").unwrap();

        assert_eq!(begun, MergeBeginResult::FastForwarded);
        assert_eq!(repository.id_of("HEAD"), repository.id_of("feature"));
    }

    #[test]
    fn waits_for_the_message_of_one_strictly_ahead_where_the_user_turned_fast_forward_off() {
        let repository = feature_ahead();
        repository.set_config(&[("merge.ff", "false")]);
        let before = repository.id_of("HEAD");

        let begun = begin(&repository, "feature").unwrap();

        assert_eq!(begun, ready("Merge branch 'feature'\n"));
        assert_eq!(repository.id_of("HEAD"), before);
    }

    #[test]
    fn has_nothing_to_do_where_the_branch_is_merged_already() {
        let repository = feature_ahead();
        begin(&repository, "feature").unwrap();

        let begun = begin(&repository, "feature").unwrap();

        assert_eq!(begun, MergeBeginResult::UpToDate);
        assert!(!is_merging(&repository.repo()));
    }

    #[test]
    fn does_something_where_the_user_has_git_squash_the_branch_into_the_index() {
        let repository = feature_ahead();
        repository.set_config(&[("branch.main.mergeOptions", "--squash")]);

        let begun = begin(&repository, "feature").unwrap();

        assert_ne!(begun, MergeBeginResult::UpToDate);
        assert_eq!(repository.paths_staged_over_head(), ["feature.txt"]);
    }

    #[test]
    fn stages_what_merges_cleanly_and_waits_for_the_message() {
        let repository = diverged();
        let before = repository.id_of("HEAD");

        let begun = begin(&repository, "feature").unwrap();

        assert_eq!(begun, ready("Merge branch 'feature'\n"));
        assert!(is_merging(&repository.repo()));
        assert_eq!(repository.id_of("HEAD"), before);
        assert_eq!(repository.paths_staged_over_head(), ["feature.txt"]);
    }

    #[test]
    fn names_the_branch_it_goes_into_where_that_is_not_the_default_one() {
        let repository = diverged();
        git(repository.repo_path(), &["switch", "--create", "devel"]);

        let begun = begin(&repository, "feature").unwrap();

        assert_eq!(begun, ready("Merge branch 'feature' into devel\n"));
    }

    #[test]
    fn stops_on_a_conflict() {
        let repository = diverged_on_one_file();

        let begun = begin(&repository, "feature").unwrap();

        assert_eq!(begun, stopped_on(repository.id_of("feature")));
        assert!(is_merging(&repository.repo()));
    }

    #[test]
    fn stops_where_git_resolved_the_conflicts_from_memory() {
        let repository = diverged_on_one_file();
        repository.set_config(&[("rerere.enabled", "true"), ("rerere.autoupdate", "true")]);
        begin(&repository, "feature").unwrap();
        stage(&repository.repo(), &[("file.txt", "resolved")]);
        conclude(&repository.repo(), "Merge feature", on_path).unwrap();
        git(repository.repo_path(), &["reset", "--hard", "HEAD~1"]);

        let begun = begin(&repository, "feature").unwrap();

        assert_eq!(begun, stopped_on(repository.id_of("feature")));
    }

    #[test]
    fn leaves_only_what_another_writer_staged_first_over_the_commit_it_moves_to() {
        let repository = feature_ahead();

        repository
            .act_while_another_writer_stages("a.txt", || begin(&repository, "feature"))
            .unwrap();

        assert_eq!(repository.paths_staged_over_head(), ["a.txt"]);
    }
}

mod the_branch_it_merges {
    use super::*;

    #[test]
    fn goes_by_the_name_a_user_types_in_the_message() {
        let begun = begin(&diverged(), "refs/heads/feature").unwrap();

        assert_eq!(begun, ready("Merge branch 'feature'\n"));
    }

    #[test]
    fn goes_by_the_name_a_user_types_where_that_could_start_a_commits_id() {
        let repository = diverged();
        git(repository.repo_path(), &["branch", "cafe", "feature"]);

        let begun = begin(&repository, "refs/heads/cafe").unwrap();

        assert_eq!(begun, ready("Merge branch 'cafe'\n"));
    }

    #[test]
    fn is_the_one_chosen_where_a_tag_has_its_name() {
        let repository = diverged();
        git(repository.repo_path(), &["tag", "feature", "main"]);

        begin(&repository, "refs/heads/feature").unwrap();

        assert_eq!(
            merge_heads(&repository.repo()).unwrap(),
            [repository.id_of("refs/heads/feature")]
        );
    }

    #[test]
    fn is_the_one_chosen_where_its_name_is_the_id_of_another_commit() {
        let repository = diverged();
        let named = format!("refs/heads/{}", repository.id_of("HEAD~1"));
        git(
            repository.repo_path(),
            &["update-ref", &named, "refs/heads/feature"],
        );

        begin(&repository, &named).unwrap();

        assert_eq!(
            merge_heads(&repository.repo()).unwrap(),
            [repository.id_of("feature")]
        );
    }

    /// Git reads a dash as the branch checked out before this one, here `devel`.
    #[test]
    fn is_the_one_chosen_where_its_name_is_a_dash() {
        let repository = diverged();
        git(repository.repo_path(), &["switch", "--create", "devel"]);
        git(repository.repo_path(), &["switch", "main"]);
        git(
            repository.repo_path(),
            &["update-ref", "refs/heads/-", "refs/heads/feature"],
        );

        begin(&repository, "refs/heads/-").unwrap();

        assert_eq!(
            merge_heads(&repository.repo()).unwrap(),
            [repository.id_of("feature")]
        );
    }

    /// Git reads options before names, so a name taken for one would change which branch
    /// is merged. Whoever writes to the repository chooses its branch names.
    #[test]
    fn is_never_taken_for_an_option() {
        let repository = one_commit();
        git(
            repository.repo_path(),
            &["update-ref", "refs/heads/--no-ff", "HEAD"],
        );

        let begun = begin(&repository, "--no-ff").unwrap();

        assert_eq!(begun, MergeBeginResult::UpToDate);
    }
}

mod one_git_refuses {
    use super::*;

    #[test]
    fn names_the_untracked_file_in_its_way() {
        let repository = TestRepository::builder()
            .with_file("file.txt", "hello")
            .with_commit("Initial commit")
            .with_branch("other")
            .with_file("conflict.rs", "theirs")
            .with_commit("Main commit")
            .checkout("other")
            .with_file("other.txt", "other")
            .with_commit("Other commit")
            .build();
        repository.write("conflict.rs", "mine");

        let refused = begin(&repository, "main").unwrap_err();

        assert_eq!(refused.code, Code::MergeError);
        assert!(refused.message.contains("conflict.rs"), "{refused:?}");
    }

    #[test]
    fn is_refused_while_another_is_stopped_on_a_conflict() {
        let repository = merge_stopped_on_a_conflict();

        let refused = begin(&repository, "feature").unwrap_err();

        assert_eq!(refused.code, Code::MergeError);
    }

    #[test]
    fn leaves_what_another_writer_staged_first() {
        let repository = diverged();

        let refused = repository
            .act_while_another_writer_stages("a.txt", || begin(&repository, "feature"))
            .unwrap_err();

        assert_eq!(refused.code, Code::MergeError);
        assert!(!is_merging(&repository.repo()));
        assert_eq!(repository.paths_staged_over_head(), ["a.txt"]);
    }
}

mod concluding_one {
    use super::*;

    #[test]
    fn commits_the_resolution_under_the_message_as_it_was_written() {
        let repository = merge_stopped_on_a_conflict();
        stage(&repository.repo(), &[("file.txt", "resolved")]);
        let parents = ["HEAD", "feature"].map(|name| repository.id_of(name));
        let message = "#123 merge the feature\n\n# Why\nit is ready\n";

        conclude(&repository.repo(), message, on_path).unwrap();

        let made = repository.commit_at("HEAD");
        assert_eq!(made.message, message);
        assert_eq!(made.parents, parents);
        assert!(!is_merging(&repository.repo()));
    }

    #[test]
    fn takes_in_what_another_writer_staged_first() {
        let repository = merge_stopped_on_a_conflict();
        stage(&repository.repo(), &[("file.txt", "resolved")]);

        repository
            .act_while_another_writer_stages("a.txt", || {
                conclude(&repository.repo(), "Merge feature", on_path)
            })
            .unwrap();

        repository.assert_head_has_file("a.txt");
        assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
    }

    #[test]
    fn commits_none_of_what_is_staged_where_it_was_ended_elsewhere() {
        let repository = merge_stopped_on_a_conflict();
        abort(&repository.repo(), on_path).unwrap();
        stage(&repository.repo(), &[("file.txt", "unrelated")]);
        let before = repository.id_of("HEAD");

        let refused = conclude(&repository.repo(), "Merge feature", on_path).unwrap_err();

        assert_eq!(refused.code, Code::MergeError);
        assert_eq!(
            refused.message,
            "The merge has already ended, so nothing was committed."
        );
        assert_eq!(repository.id_of("HEAD"), before);
    }
}

mod aborting_one {
    use super::*;

    #[test]
    fn gives_the_branch_its_files_back() {
        let repository = merge_stopped_on_a_conflict();

        abort(&repository.repo(), on_path).unwrap();

        assert!(!is_merging(&repository.repo()));
        repository.assert_file_content("file.txt", "main content");
        repository.assert_status_clean();
    }

    #[test]
    fn leaves_no_conflict_where_another_writer_staged_first() {
        let repository = merge_stopped_on_a_conflict();

        repository
            .act_while_another_writer_stages("a.txt", || abort(&repository.repo(), on_path))
            .unwrap();

        assert!(!repository.repo().index().unwrap().has_conflicts());
    }

    #[test]
    fn is_refused_where_none_is_under_way() {
        let refused = abort(&one_commit().repo(), on_path).unwrap_err();

        assert_eq!(refused.code, Code::MergeError);
    }
}

mod fast_forwarding {
    use super::*;

    #[test]
    fn moves_head_to_the_commit() {
        let repository = feature_ahead();
        let ahead = repository.id_of("feature");

        fast_forward(&repository.repo(), ahead, on_path).unwrap();

        assert_eq!(repository.id_of("HEAD"), ahead);
    }

    #[test]
    fn moves_nothing_where_the_commit_needs_a_merge() {
        let repository = diverged();
        let before = repository.id_of("HEAD");

        let refused =
            fast_forward(&repository.repo(), repository.id_of("feature"), on_path).unwrap_err();

        assert_eq!(refused.code, Code::NotFastForward);
        assert_eq!(repository.id_of("HEAD"), before);
    }

    #[test]
    fn leaves_only_what_another_writer_staged_first_over_the_commit() {
        let repository = feature_ahead();

        repository
            .act_while_another_writer_stages("a.txt", || {
                fast_forward(&repository.repo(), repository.id_of("feature"), on_path)
            })
            .unwrap();

        assert_eq!(repository.paths_staged_over_head(), ["a.txt"]);
    }
}

mod the_answer_the_window_reads {
    use super::*;

    #[test]
    fn is_only_its_kind_after_a_fast_forward() {
        assert_eq!(
            serde_json::to_value(MergeBeginResult::FastForwarded).unwrap(),
            json!({ "kind": "fast_forwarded" })
        );
    }

    #[test]
    fn names_the_commit_that_conflicts() {
        assert_eq!(
            serde_json::to_value(stopped_on(CommitId::repeating('a'))).unwrap(),
            json!({ "kind": "stopped", "operation": "merge", "commit": "a".repeat(40) })
        );
    }

    #[test]
    fn carries_the_message_of_a_merge_that_waits_for_it() {
        assert_eq!(
            serde_json::to_value(ready("Merge branch 'topic'")).unwrap(),
            json!({ "kind": "ready", "message": "Merge branch 'topic'" })
        );
    }
}
