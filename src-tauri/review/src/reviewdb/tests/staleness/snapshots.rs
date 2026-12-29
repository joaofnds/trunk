mod edits;

use trunk_git::test_repo::conflict;

use crate::repository_manifest::repository_manifest;
use crate::reviewdb::stale;
use crate::reviewdb::tests::fixtures::anchored_threads::{
    a_thread_on_a_workdir_snapshot, a_thread_on_an_index_snapshot,
    a_thread_on_the_uncommitted_changes_as_a_whole,
};
use crate::test_review::{Comment, ReviewRepo, diff_lines, lines_of, writing_elsewhere};

mod when_the_file_was_edited {
    use super::edits::edited_since_the_comment;
    use super::*;

    #[test]
    fn the_thread_goes_stale() {
        let repo = edited_since_the_comment();

        let changed = repo.recompute_stale();

        assert_eq!(changed, 1);
        assert!(repo.only_thread().stale);
    }

    #[test]
    fn the_thread_goes_stale_over_a_staged_copy_of_what_it_was_on() {
        let (repo, _) = a_thread_on_a_workdir_snapshot();
        repo.stage();
        repo.edit("edited again");

        let changed = repo.recompute_stale();

        assert_eq!(changed, 1);
        assert!(repo.only_thread().stale);
    }

    #[test]
    fn the_store_announces_it_moved() {
        let repo = edited_since_the_comment();
        let before = repo.revision();

        repo.recompute_stale();

        assert!(repo.revision() > before);
    }

    #[test]
    fn marking_the_thread_leaves_the_repository_untouched() {
        let repo = edited_since_the_comment();
        let before = repository_manifest(repo.context.repo_path());

        repo.recompute_stale();

        assert_eq!(repository_manifest(repo.context.repo_path()), before);
    }

    #[test]
    fn undoing_the_edit_clears_the_marker() {
        let repo = edited_since_the_comment();
        repo.recompute_stale();
        repo.edit("edited");

        let changed = repo.recompute_stale();

        assert_eq!(changed, 1);
        assert!(!repo.only_thread().stale);
    }

    #[test]
    fn clearing_the_marker_leaves_the_repository_untouched() {
        let repo = edited_since_the_comment();
        repo.recompute_stale();
        repo.edit("edited");
        let before = repository_manifest(repo.context.repo_path());

        repo.recompute_stale();

        assert_eq!(repository_manifest(repo.context.repo_path()), before);
    }
}

mod when_another_file_was_edited {
    use super::*;

    #[test]
    fn the_thread_stays_fresh() {
        let (repo, _) = a_thread_on_a_workdir_snapshot();
        repo.edit_file("b.txt", "edited");

        let changed = repo.recompute_stale();

        assert_eq!(changed, 0);
        assert!(!repo.only_thread().stale);
    }

    #[test]
    fn a_thread_on_what_was_staged_stays_fresh() {
        let repo = a_thread_on_an_index_snapshot();
        repo.edit("worktree");
        repo.edit_file("b.txt", "staged");
        repo.stage_file("b.txt");

        let changed = repo.recompute_stale();

        assert_eq!(changed, 0);
        assert!(!repo.only_thread().stale);
    }

    #[test]
    fn a_thread_on_what_was_staged_stays_fresh_beside_a_conflict() {
        let repo = a_thread_on_an_index_snapshot();
        conflict(&repo.context.repo(), "b.txt", ["base", "ours", "theirs"]);
        repo.edit("worktree");

        let changed = repo.recompute_stale();

        assert_eq!(changed, 0);
        assert!(!repo.only_thread().stale);
    }

    #[test]
    fn only_the_thread_on_that_file_goes_stale() {
        let repo = ReviewRepo::new();
        repo.edit_file("b.txt", "one");
        let snapshot = repo.snapshot("edited", 1_000);
        let untouched = repo.comment_on(snapshot, 1_000);
        let on_the_other = diff_lines(snapshot, lines_of("b.txt", 1..=1));
        let touched = repo.submit(Comment::saying("why?").on(on_the_other), 1_000);
        repo.edit_file("b.txt", "edited");

        repo.recompute_stale();

        assert!(repo.thread(&touched).thread.stale);
        assert!(!repo.thread(&untouched).thread.stale);
    }

    #[test]
    fn a_thread_on_the_changes_as_a_whole_goes_stale() {
        let repo = a_thread_on_the_uncommitted_changes_as_a_whole();
        repo.edit_file("b.txt", "edited");

        let changed = repo.recompute_stale();

        assert_eq!(changed, 1);
        assert!(repo.only_thread().stale);
    }
}

mod when_the_snapshot_is_current {
    use super::*;

    #[test]
    fn the_thread_stays_fresh() {
        let (repo, _) = a_thread_on_a_workdir_snapshot();

        let changed = repo.recompute_stale();

        assert_eq!(changed, 0);
        assert!(!repo.only_thread().stale);
    }

    #[test]
    fn a_pass_waits_for_no_other_writer() {
        let (repo, _) = a_thread_on_a_workdir_snapshot();
        let _writer = writing_elsewhere(&repo.context);

        let changed = stale::recompute(&repo.store, &repo.canonical);

        assert_eq!(changed, Ok(0));
    }

    #[test]
    fn a_pass_over_the_refs_waits_for_no_other_writer() {
        let (repo, _) = a_thread_on_a_workdir_snapshot();
        let _writer = writing_elsewhere(&repo.context);

        let changed = stale::recompute_refs(&repo.store, &repo.canonical);

        assert_eq!(changed, Ok(0));
    }

    #[test]
    fn a_pass_leaves_the_repository_untouched() {
        let (repo, _) = a_thread_on_a_workdir_snapshot();
        let before = repository_manifest(repo.context.repo_path());

        repo.recompute_stale();

        assert_eq!(repository_manifest(repo.context.repo_path()), before);
    }
}

mod of_what_was_staged {
    use super::*;

    #[test]
    fn stays_fresh_while_the_index_still_holds_it() {
        let repo = a_thread_on_an_index_snapshot();
        repo.edit("worktree");

        let changed = repo.recompute_stale();

        assert_eq!(changed, 0);
        assert!(!repo.only_thread().stale);
    }

    #[test]
    fn goes_stale_once_neither_the_index_nor_the_worktree_holds_it() {
        let repo = a_thread_on_an_index_snapshot();
        repo.edit("new index");
        repo.stage();
        repo.edit("worktree");

        let changed = repo.recompute_stale();

        assert_eq!(changed, 1);
        assert!(repo.only_thread().stale);
    }

    #[test]
    fn leaves_the_index_and_the_worktree_untouched() {
        let repo = a_thread_on_an_index_snapshot();
        repo.edit("new index");
        repo.stage();
        repo.edit("worktree");
        let before = repository_manifest(repo.context.repo_path());

        repo.recompute_stale();

        assert_eq!(repository_manifest(repo.context.repo_path()), before);
    }
}
