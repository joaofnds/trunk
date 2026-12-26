use super::fixture::{
    alias, amend_as, four_commits, list_from, list_since, point_at, summaries_of, with_a_merge,
};
use crate::error::Code;
use crate::operation::interactive_rebase::todo::RebaseTodoItem;
use crate::test_repo::histories::{diverged, feature_ahead, one_commit};
use crate::test_repo::{TestRepository, by, commit_files_as, git, set_a_remote_that_will_not_load};

mod from_a_commit {
    use super::*;

    #[test]
    fn holds_it_and_the_ones_after_it_the_oldest_first() {
        let (repository, [c1, c2, ..]) = four_commits();

        let todo = list_from(&repository, c2).unwrap();

        assert_eq!(summaries_of(&todo), ["C2", "C3", "C4"]);
        assert_eq!(todo.base_oid, Some(c1));
    }

    #[test]
    fn has_no_base_where_it_is_the_root() {
        let (repository, [c1, ..]) = four_commits();

        let todo = list_from(&repository, c1).unwrap();

        assert_eq!(summaries_of(&todo), ["C1", "C2", "C3", "C4"]);
        assert_eq!(todo.base_oid, None);
    }

    #[test]
    fn has_each_message_as_it_was_written_beside_its_summary() {
        let repository = one_commit();
        let message = "Summary\nin two lines\n\nWhy it\nchanged\n";
        commit_files_as(
            &repository.repo(),
            &[("a.txt", Some("a"))],
            &by("Mia", 100),
            message,
        );
        let commit = repository.id_of("HEAD");

        let todo = list_from(&repository, commit).unwrap();

        assert_eq!(
            todo.items,
            [RebaseTodoItem {
                oid: commit,
                short_oid: commit.to_string()[..7].to_owned(),
                summary: "Summary in two lines".to_owned(),
                message: message.to_owned(),
                author_name: "Mia".to_owned(),
                author_timestamp: 100,
            }]
        );
    }

    #[test]
    fn dates_an_amended_commit_by_its_author_and_not_by_who_amended_it() {
        let repository = one_commit();
        commit_files_as(
            &repository.repo(),
            &[("a.txt", Some("a"))],
            &by("Mia", 100),
            "Change a",
        );
        amend_as(&repository, &by("Leo", 200));

        let todo = list_from(&repository, repository.id_of("HEAD")).unwrap();

        let [item] = todo.items.as_slice() else {
            panic!("the list holds the amended commit alone: {:?}", todo.items);
        };
        assert_eq!(
            (item.author_name.as_str(), item.author_timestamp),
            ("Mia", 100)
        );
    }

    #[test]
    fn names_the_branch_at_its_base_before_a_remote_tracking_one() {
        let (repository, [c1, c2, ..]) = four_commits();
        point_at(&repository, "refs/remotes/origin/fetched", c1);
        point_at(&repository, "refs/heads/release", c1);

        let todo = list_from(&repository, c2).unwrap();

        assert_eq!(todo.base_branch.as_deref(), Some("release"));
    }

    #[test]
    fn names_the_remote_tracking_branch_at_its_base_and_not_the_remotes_head() {
        let (repository, [c1, c2, ..]) = four_commits();
        point_at(&repository, "refs/remotes/origin/base", c1);
        alias(
            &repository,
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/base",
        );

        let todo = list_from(&repository, c2).unwrap();

        assert_eq!(todo.base_branch.as_deref(), Some("origin/base"));
    }

    #[test]
    fn names_that_branch_and_not_the_remotes_head_where_the_remote_will_not_load() {
        let (repository, [c1, c2, ..]) = four_commits();
        set_a_remote_that_will_not_load(&repository.repo(), "my/fork");
        point_at(&repository, "refs/remotes/my/fork/topic", c1);
        alias(
            &repository,
            "refs/remotes/my/fork/HEAD",
            "refs/remotes/my/fork/topic",
        );

        let todo = list_from(&repository, c2).unwrap();

        assert_eq!(todo.base_branch.as_deref(), Some("my/fork/topic"));
    }

    #[test]
    fn names_a_remote_tracking_branch_whose_own_name_ends_in_head() {
        let (repository, [c1, c2, ..]) = four_commits();
        point_at(&repository, "refs/remotes/origin/release/HEAD", c1);

        let todo = list_from(&repository, c2).unwrap();

        assert_eq!(todo.base_branch.as_deref(), Some("origin/release/HEAD"));
    }
}

mod since_a_branch {
    use super::*;

    #[test]
    fn holds_the_commits_after_the_one_they_share() {
        let repository = diverged();

        let todo = list_since(&repository, "feature").unwrap();

        assert_eq!(summaries_of(&todo), ["Main commit"]);
        assert_eq!(todo.base_oid, Some(repository.id_of("main~1")));
    }

    #[test]
    fn is_empty_and_names_no_base_where_that_branch_has_every_commit() {
        let repository = feature_ahead();

        let todo = list_since(&repository, "feature").unwrap();

        assert_eq!(todo.items, []);
        assert_eq!(todo.base_branch, None);
    }

    #[test]
    fn says_so_where_they_share_no_history() {
        let repository = one_commit();
        git(repository.repo_path(), &["switch", "--orphan", "unrelated"]);
        commit_files_as(
            &repository.repo(),
            &[("a.txt", Some("a"))],
            &by("Mia", 100),
            "Unrelated root",
        );

        let refused = list_since(&repository, "main").unwrap_err();

        assert_eq!(refused.code, Code::ForkPointError);
        assert_eq!(
            refused.message,
            "main shares no history with the current branch"
        );
    }

    #[test]
    fn is_refused_where_that_branch_is_gone() {
        let refused = list_since(&one_commit(), "gone").unwrap_err();

        assert_eq!(refused.code, Code::ForkPointError);
    }
}

mod over_a_merge {
    use super::*;

    #[test]
    fn is_refused_naming_it() {
        let repository = with_a_merge();
        let merge = repository.id_of("HEAD~1");

        let refused = list_from(&repository, repository.id_of("HEAD~2")).unwrap_err();

        assert_eq!(refused.code, Code::RebaseHasMerge);
        assert_eq!(
            refused.message,
            format!(
                "Interactive rebase can't replay merge commits. {} Merge branch 'side' is a merge in this range.",
                merge.short()
            )
        );
    }

    #[test]
    fn is_refused_naming_the_oldest_of_several_and_counting_the_others() {
        let repository = TestRepository::builder()
            .with_file("a.txt", "a")
            .with_commit("A")
            .with_branch("first")
            .checkout("first")
            .with_file("first.txt", "first")
            .with_commit("First")
            .checkout("main")
            .with_file("b.txt", "b")
            .with_commit("B")
            .merge("first")
            .with_branch("second")
            .checkout("second")
            .with_file("second.txt", "second")
            .with_commit("Second")
            .checkout("main")
            .merge("second")
            .build();
        let oldest = repository.id_of("HEAD~1");

        let refused = list_from(&repository, repository.id_of("HEAD~2")).unwrap_err();

        assert_eq!(
            refused.message,
            format!(
                "Interactive rebase can't replay merge commits. {} Merge branch 'first' is a merge in this range, and 1 more.",
                oldest.short()
            )
        );
    }

    #[test]
    fn is_refused_from_the_merge_itself() {
        let repository = with_a_merge();

        let refused = list_from(&repository, repository.id_of("HEAD~1")).unwrap_err();

        assert_eq!(refused.code, Code::RebaseHasMerge);
    }

    #[test]
    fn is_fine_where_the_merge_is_its_base() {
        let repository = with_a_merge();

        let todo = list_from(&repository, repository.id_of("HEAD")).unwrap();

        assert_eq!(summaries_of(&todo), ["C"]);
        assert_eq!(todo.base_oid, Some(repository.id_of("HEAD~1")));
    }
}
