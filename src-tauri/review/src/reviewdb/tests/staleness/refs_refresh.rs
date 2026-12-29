use crate::resolution::OrphanReason;
use crate::reviewdb::tests::fixtures::anchored_threads::{
    a_repo_with_a_pinned_block, a_thread_on_a_workdir_snapshot,
};
use crate::reviewdb::tests::fixtures::lost_object::LostObject;
use crate::reviewdb::tests::fixtures::objects;
use crate::test_review::ReviewRepo;

mod of_a_thread_on_a_current_file {
    use super::*;

    #[test]
    fn leaves_an_edit_to_the_full_pass() {
        let repo = a_repo_with_a_pinned_block("a.txt", "pinned\n", "pinned", 1);
        repo.edit("changed\n");

        let changed = repo.recompute_refs();

        assert_eq!(changed, 0);
        assert!(!repo.only_thread().stale);
    }

    #[test]
    fn has_no_commit_to_resolve() {
        let repo = a_repo_with_a_pinned_block("a.txt", "pinned\n", "pinned", 1);

        assert_eq!(repo.resolved_commits(), []);
    }
}

mod of_a_thread_on_a_snapshot {
    use super::*;

    #[test]
    fn leaves_an_edit_to_the_full_pass() {
        let (repo, _) = a_thread_on_a_workdir_snapshot();
        repo.edit("changed\n");

        let changed = repo.recompute_refs();

        assert_eq!(changed, 0);
        assert!(!repo.only_thread().stale);
    }

    #[test]
    fn keeps_the_marker_the_full_pass_set() {
        let (repo, _) = a_thread_on_a_workdir_snapshot();
        repo.edit("changed\n");
        repo.recompute_stale();

        let changed = repo.recompute_refs();

        assert_eq!(changed, 0);
        assert!(repo.only_thread().stale);
    }

    #[test]
    fn finds_the_snapshot_gone_once_its_object_is_lost() {
        let (repo, snapshot) = a_thread_on_a_workdir_snapshot();

        LostObject::from(&repo.context, snapshot);

        assert_eq!(repo.resolved_commits(), [Err(OrphanReason::CommitGone)]);
    }

    #[test]
    fn leaves_a_lost_snapshot_to_the_full_pass() {
        let (repo, snapshot) = a_thread_on_a_workdir_snapshot();
        LostObject::from(&repo.context, snapshot);

        let changed = repo.recompute_refs();

        assert_eq!(changed, 0);
        assert!(!repo.only_thread().stale);
    }

    #[test]
    fn keeps_the_marker_of_an_edit_once_the_object_is_back() {
        let (repo, snapshot) = a_thread_on_a_workdir_snapshot();
        repo.edit("changed\n");
        repo.recompute_stale();
        LostObject::from(&repo.context, snapshot).give_back();

        let changed = repo.recompute_refs();

        assert_eq!(changed, 0);
        assert!(repo.only_thread().stale);
        assert_eq!(repo.resolved_commits(), [Ok(())]);
    }
}

mod of_a_thread_on_a_commit {
    use super::*;

    #[test]
    fn marks_it_once_the_commit_is_lost() {
        let repo = ReviewRepo::new();
        let commit = objects::a_commit_off_every_branch(&repo.context);
        repo.comment_on(commit, 1_000);
        LostObject::from(&repo.context, commit);

        let changed = repo.recompute_refs();

        assert_eq!(changed, 1);
        assert!(repo.only_thread().stale);
        assert_eq!(repo.resolved_commits(), [Err(OrphanReason::CommitGone)]);
    }

    #[test]
    fn clears_the_marker_once_the_commit_is_back() {
        let repo = ReviewRepo::new();
        let commit = objects::a_commit_off_every_branch(&repo.context);
        repo.comment_on(commit, 1_000);
        let lost = LostObject::from(&repo.context, commit);
        repo.recompute_refs();
        lost.give_back();

        let changed = repo.recompute_refs();

        assert_eq!(changed, 1);
        assert!(!repo.only_thread().stale);
        assert_eq!(repo.resolved_commits(), [Ok(())]);
    }
}
