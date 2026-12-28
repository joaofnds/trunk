mod redos;

use std::fs;

use super::super::{Undo, redo, undo};
use crate::commit_id::CommitId;
use crate::error::Code;
use crate::git_process::on_path;
use crate::test_repo::histories::{TwoCommits, two_commits};
use crate::test_repo::{TestRepository, commit_what_is_staged, git, stage};

mod an_undo {
    use super::*;

    #[test]
    fn moves_the_branch_back_and_keeps_what_the_commit_held_staged() {
        let TwoCommits {
            repository,
            first,
            second,
        } = two_commits();

        let undone = undo(&repository.repo(), second, on_path).unwrap();

        assert_eq!(
            undone,
            Undo {
                undone: second,
                lands_on: first,
            }
        );
        assert_eq!(repository.id_of("HEAD"), first);
        assert_eq!(repository.paths_staged_over_head(), ["second.txt"]);
    }

    #[cfg(unix)]
    #[test]
    fn takes_back_a_commit_whose_message_is_not_utf_8() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt as _;

        let TwoCommits {
            repository, second, ..
        } = two_commits();
        stage(&repository.repo(), &[("third.txt", "latin")]);
        git(
            repository.repo_path(),
            &[
                OsStr::new("-c"),
                OsStr::new("i18n.commitEncoding=ISO-8859-1"),
                OsStr::new("commit"),
                OsStr::new("--quiet"),
                OsStr::new("-m"),
                OsStr::from_bytes(b"caf\xe9"),
            ],
        );

        undo(&repository.repo(), repository.id_of("HEAD"), on_path).unwrap();

        assert_eq!(repository.id_of("HEAD"), second);
    }

    #[test]
    fn takes_nothing_back_once_head_is_not_the_commit_it_was_pressed_on() {
        let TwoCommits {
            repository,
            first,
            second,
        } = two_commits();

        let refused = undo(&repository.repo(), first, on_path).unwrap_err();

        assert_eq!(refused.code, Code::UndoStale);
        assert_eq!(repository.id_of("HEAD"), second);
    }

    #[test]
    fn leaves_the_commit_another_writer_made_first() {
        let TwoCommits {
            repository, second, ..
        } = two_commits();

        let refused = repository
            .act_while_another_writer(
                |_| (),
                |repo, ()| commit_what_is_staged(repo),
                || undo(&repository.repo(), second, on_path),
            )
            .unwrap_err();

        assert_eq!(refused.code, Code::UndoStale);
        let head = repository.commit_at("HEAD");
        assert_eq!(head.message, "Committed meanwhile");
        assert_eq!(head.parents, [second]);
    }

    #[test]
    fn says_the_branch_has_no_commit_rather_than_that_head_moved() {
        let refused = undo(
            &TestRepository::new_empty().repo(),
            CommitId::repeating('0'),
            on_path,
        )
        .unwrap_err();

        assert_eq!(refused.code, Code::GitUnbornBranch);
    }

    #[test]
    fn says_heads_log_will_not_read_rather_than_that_nothing_is_there_to_undo() {
        let TwoCommits {
            repository, second, ..
        } = two_commits();
        let head_log = repository.repo().path().join("logs/HEAD");
        fs::remove_file(&head_log).unwrap();
        fs::create_dir(&head_log).unwrap();

        let refused = undo(&repository.repo(), second, on_path).unwrap_err();

        assert_eq!(refused.code, Code::GitError);
        assert_eq!(repository.id_of("HEAD"), second);
    }
}

mod a_redo {
    use super::redos::{after_an_undo, after_an_undo_that_a_merge_followed};
    use super::*;

    #[test]
    fn puts_the_commit_back_on_the_branch() {
        let (repository, undone) = after_an_undo();

        redo(&repository.repo(), undone, on_path).unwrap();

        assert_eq!(repository.id_of("HEAD"), undone.undone);
        repository.assert_status_clean();
    }

    #[test]
    fn keeps_what_was_staged_and_written_since_the_undo() {
        let (repository, undone) = after_an_undo();
        stage(&repository.repo(), &[("later.txt", "staged")]);
        repository.write("file.txt", "edited");

        redo(&repository.repo(), undone, on_path).unwrap();

        assert_eq!(repository.paths_staged_over_head(), ["later.txt"]);
        repository.assert_file_content("file.txt", "edited");
    }

    #[test]
    fn leaves_orig_head_where_the_branch_was() {
        let (repository, undone) = after_an_undo();

        redo(&repository.repo(), undone, on_path).unwrap();

        assert_eq!(repository.id_of("ORIG_HEAD"), undone.lands_on);
    }

    #[test]
    fn is_not_led_astray_by_a_file_named_like_the_commit() {
        let (repository, undone) = after_an_undo();
        repository.write(&undone.undone.to_string(), "");

        redo(&repository.repo(), undone, on_path).unwrap();

        assert_eq!(repository.id_of("HEAD"), undone.undone);
    }

    #[test]
    fn waits_for_a_merge_started_since_the_undo() {
        let (repository, undone) = after_an_undo_that_a_merge_followed();

        let refused = redo(&repository.repo(), undone, on_path).unwrap_err();

        assert_eq!(refused.code, Code::OpInProgressLocal);
        assert_eq!(repository.id_of("HEAD"), undone.lands_on);
    }

    #[test]
    fn leaves_the_commit_another_writer_made_first() {
        let (repository, undone) = after_an_undo();

        let refused = repository
            .act_while_another_writer(
                |_| (),
                |repo, ()| commit_what_is_staged(repo),
                || redo(&repository.repo(), undone, on_path),
            )
            .unwrap_err();

        assert_eq!(refused.code, Code::RedoStale);
        assert_eq!(repository.commit_at("HEAD").message, "Committed meanwhile");
    }
}
