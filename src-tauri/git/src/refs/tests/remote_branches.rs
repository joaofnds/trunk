mod listings;
mod remote_topics;

use super::commits::{commit_file, fixture_on_main};
use crate::test_repo::set_a_remote_that_will_not_load;
use listings::{branch, listed, names_and_remotes};
use remote_topics::{point, repo_with_remote_fetching, repo_with_remote_topic};

mod listing {
    use super::*;

    #[test]
    fn keeps_a_direct_ref_whose_name_ends_in_head() {
        let (_dir, mut repo, tip) = repo_with_remote_topic("origin");
        repo.reference("refs/remotes/origin/release/HEAD", tip, false, "fetch")
            .unwrap();

        assert_eq!(
            names_and_remotes(&mut repo),
            [
                listed("origin/release/HEAD", Some("origin")),
                listed("origin/topic", Some("origin")),
            ]
        );
    }

    #[test]
    fn hides_the_head_alias_of_a_remote_with_a_slash_in_its_name() {
        let (_dir, mut repo, _) = repo_with_remote_topic("my/fork");
        point(
            &repo,
            "refs/remotes/my/fork/HEAD",
            "refs/remotes/my/fork/topic",
        );

        assert_eq!(
            names_and_remotes(&mut repo),
            [listed("my/fork/topic", Some("my/fork"))]
        );
    }

    #[test]
    fn hides_the_head_alias_of_a_remote_that_will_not_load() {
        let (_dir, mut repo) = fixture_on_main();
        let tip = commit_file(&repo, "a", "1");
        set_a_remote_that_will_not_load(&repo, "my/fork");
        repo.reference("refs/remotes/my/fork/topic", tip, false, "fetch")
            .unwrap();
        point(
            &repo,
            "refs/remotes/my/fork/HEAD",
            "refs/remotes/my/fork/topic",
        );

        assert_eq!(
            names_and_remotes(&mut repo),
            [listed("my/fork/topic", None)]
        );
    }

    #[test]
    fn keeps_a_symbolic_ref_outside_the_remote_head_slot() {
        let (_dir, mut repo, _) = repo_with_remote_topic("origin");
        repo.remote_with_fetch(
            "origin/release",
            "file:///elsewhere",
            "+refs/heads/*:refs/remotes/fork-cache/*",
        )
        .unwrap();
        point(
            &repo,
            "refs/remotes/origin/release/HEAD",
            "refs/remotes/origin/topic",
        );

        assert_eq!(
            names_and_remotes(&mut repo),
            [
                listed("origin/release/HEAD", Some("origin")),
                listed("origin/topic", Some("origin")),
            ]
        );
    }

    #[test]
    fn keeps_a_symbolic_head_slot_another_remote_fetches_into() {
        let (_dir, mut repo, _) = repo_with_remote_fetching(
            "origin",
            "+refs/heads/*:refs/remotes/cache/*",
            "refs/remotes/cache/topic",
        );
        point(&repo, "refs/remotes/cache/HEAD", "refs/remotes/cache/topic");

        assert_eq!(
            names_and_remotes(&mut repo),
            [
                listed("cache/HEAD", Some("origin")),
                listed("cache/topic", Some("origin")),
            ]
        );
    }

    #[test]
    fn omits_a_dangling_symbolic_ref() {
        let (_dir, mut repo, _) = repo_with_remote_topic("origin");
        point(
            &repo,
            "refs/remotes/origin/release/HEAD",
            "refs/remotes/origin/missing",
        );

        assert_eq!(
            names_and_remotes(&mut repo),
            [listed("origin/topic", Some("origin"))]
        );
    }

    /// libgit2 reads a fetch destination written as `remotes/...` as `refs/remotes/...`.
    #[test]
    fn names_the_remote_of_a_fetch_destination_written_without_refs() {
        let (_dir, mut repo, _) = repo_with_remote_fetching(
            "short",
            "+refs/heads/*:remotes/short/*",
            "refs/remotes/short/topic",
        );

        assert_eq!(
            names_and_remotes(&mut repo),
            [listed("short/topic", Some("short"))]
        );
    }

    #[test]
    fn names_no_remote_when_two_remotes_fetch_into_the_ref() {
        let (_dir, mut repo, _) = repo_with_remote_topic("origin");
        repo.remote_with_fetch(
            "mirror",
            "file:///elsewhere",
            "+refs/heads/*:refs/remotes/origin/*",
        )
        .unwrap();

        assert_eq!(names_and_remotes(&mut repo), [listed("origin/topic", None)]);
    }

    #[test]
    fn names_the_remote_when_another_remote_only_pushes_into_the_ref() {
        let (_dir, mut repo, _) = repo_with_remote_topic("origin");
        repo.remote("backup", "file:///elsewhere").unwrap();
        repo.remote_add_push("backup", "+refs/remotes/origin/*:refs/remotes/origin/*")
            .unwrap();

        assert_eq!(
            names_and_remotes(&mut repo),
            [listed("origin/topic", Some("origin"))]
        );
    }

    #[test]
    fn names_no_remote_for_a_ref_no_remote_fetches_into() {
        let (_dir, mut repo, tip) = repo_with_remote_topic("origin");
        repo.reference("refs/remotes/gone/topic", tip, false, "fetch")
            .unwrap();

        assert_eq!(
            names_and_remotes(&mut repo),
            [
                listed("gone/topic", None),
                listed("origin/topic", Some("origin")),
            ]
        );
    }
}

mod remote_and_name {
    use super::*;

    #[test]
    fn splits_after_a_remote_whose_name_holds_a_slash() {
        let branch = branch("my/fork/team/topic", Some("my/fork"));

        assert_eq!(branch.remote_and_name(), (Some("my/fork"), "team/topic"));
    }

    #[test]
    fn splits_at_the_first_slash_when_no_remote_is_known() {
        let branch = branch("gone/team/topic", None);

        assert_eq!(branch.remote_and_name(), (Some("gone"), "team/topic"));
    }

    #[test]
    fn splits_at_the_first_slash_when_the_branch_is_outside_its_remotes_name() {
        let branch = branch("upstream/topic", Some("up"));

        assert_eq!(branch.remote_and_name(), (Some("upstream"), "topic"));
    }

    #[test]
    fn has_no_remote_when_the_name_holds_no_slash() {
        let branch = branch("standalone", None);

        assert_eq!(branch.remote_and_name(), (None, "standalone"));
    }
}
