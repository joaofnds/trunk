use super::*;
use crate::error::Code;
use crate::test_repo::{fixture, keep_an_unreadable_git_file, keep_git_files};

#[test]
fn a_repository_that_is_not_rebasing_has_none() {
    let (_dir, repo) = fixture();

    assert!(RebaseFiles::of(repo.path()).is_none());
}

#[test]
fn a_file_git_did_not_write_records_nothing() {
    let (_dir, repo) = fixture();
    keep_git_files(&repo, &[("rebase-merge/interactive", "")]);

    let rebase = RebaseFiles::of(repo.path()).unwrap();

    assert_eq!(rebase.onto().unwrap(), None);
    assert_eq!(rebase.progress().unwrap(), None);
    assert_eq!(rebase.refs_to_move().unwrap(), Vec::<Vec<u8>>::new());
}

#[test]
fn a_step_git_has_yet_to_number_records_nothing() {
    let (_dir, repo) = fixture();
    keep_git_files(
        &repo,
        &[("rebase-merge/msgnum", ""), ("rebase-merge/end", "5\n")],
    );

    let rebase = RebaseFiles::of(repo.path()).unwrap();

    assert_eq!(rebase.progress().unwrap(), None);
}

#[test]
fn a_file_that_will_not_read_is_never_taken_for_none() {
    let (_dir, repo) = fixture();
    keep_an_unreadable_git_file(&repo, "rebase-merge/head-name");

    let refused = RebaseFiles::of(repo.path()).unwrap().head_name();

    assert_eq!(refused.unwrap_err().code, Code::IoError);
}

#[test]
fn part_of_an_id_is_not_the_commit_it_replays_onto() {
    let (_dir, repo) = fixture();
    keep_git_files(&repo, &[("rebase-merge/onto", "abc1234\n")]);

    let refused = RebaseFiles::of(repo.path()).unwrap().onto();

    assert_eq!(refused.unwrap_err().code, Code::InvalidOid);
}

mod the_merge_backend {
    use super::*;

    #[test]
    fn keeps_its_progress_and_message() {
        let (_dir, repo) = fixture();
        keep_git_files(
            &repo,
            &[
                ("rebase-merge/msgnum", "2\n"),
                ("rebase-merge/end", "5\n"),
                ("rebase-merge/message", "add the parser\n"),
            ],
        );

        let rebase = RebaseFiles::of(repo.path()).unwrap();

        assert_eq!(
            rebase.progress().unwrap(),
            Some(RebaseProgress { step: 2, of: 5 })
        );
        assert_eq!(rebase.message().unwrap().as_deref(), Some("add the parser"));
    }

    #[test]
    fn keeps_no_headings_in_the_message_of_a_squash() {
        let (_dir, repo) = fixture();
        let squash = "squash 1111111111111111111111111111111111111111 # Second\n";
        let prepared = "# This is a combination of 2 commits.\nFirst\n\nSecond\n";
        keep_git_files(
            &repo,
            &[
                ("rebase-merge/done", squash),
                ("rebase-merge/message", prepared),
            ],
        );

        let message = RebaseFiles::of(repo.path()).unwrap().message();

        assert_eq!(message.unwrap().as_deref(), Some("First\n\nSecond"));
    }

    #[test]
    fn names_each_ref_it_moves_and_not_their_ids() {
        let (_dir, repo) = fixture();
        let recorded = "refs/heads/one\n1111\n2222\nrefs/heads/two\n3333\n4444\n";
        keep_git_files(&repo, &[("rebase-merge/update-refs", recorded)]);

        let moved = RebaseFiles::of(repo.path()).unwrap().refs_to_move();

        assert_eq!(
            moved.unwrap(),
            [b"refs/heads/one".to_vec(), b"refs/heads/two".to_vec()]
        );
    }

    #[test]
    fn refused_its_todo_when_it_did_none_of_it() {
        let (_dir, repo) = fixture();
        keep_git_files(&repo, &[("rebase-merge/git-rebase-todo", "pick abc1234\n")]);

        assert!(RebaseFiles::of(repo.path()).unwrap().refused_its_todo());
    }

    #[test]
    fn did_not_refuse_a_todo_it_began() {
        let (_dir, repo) = fixture();
        keep_git_files(&repo, &[("rebase-merge/done", "pick abc1234\n")]);

        assert!(!RebaseFiles::of(repo.path()).unwrap().refused_its_todo());
    }
}

mod the_apply_backend {
    use super::*;

    #[test]
    fn keeps_its_progress_and_message() {
        let (_dir, repo) = fixture();
        keep_git_files(
            &repo,
            &[
                ("rebase-apply/next", "2\n"),
                ("rebase-apply/last", "5\n"),
                ("rebase-apply/final-commit", "add the parser\n"),
            ],
        );

        let rebase = RebaseFiles::of(repo.path()).unwrap();

        assert_eq!(
            rebase.progress().unwrap(),
            Some(RebaseProgress { step: 2, of: 5 })
        );
        assert_eq!(rebase.message().unwrap().as_deref(), Some("add the parser"));
    }

    /// `git am` leaves the same directory and never writes down where to go back to there.
    #[test]
    fn is_never_taken_for_a_rebase_that_never_began() {
        let (_dir, repo) = fixture();
        keep_git_files(&repo, &[("rebase-apply/next", "1\n")]);

        assert!(!RebaseFiles::of(repo.path()).unwrap().never_began());
    }

    #[test]
    fn has_no_todo_to_refuse() {
        let (_dir, repo) = fixture();
        keep_git_files(&repo, &[("rebase-apply/next", "1\n")]);

        assert!(!RebaseFiles::of(repo.path()).unwrap().refused_its_todo());
    }
}
