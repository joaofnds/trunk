use git2::RepositoryState;

use super::*;
use crate::commit_id::CommitId;
use crate::git_process::on_path;
use crate::operation::conflict_stop::StoppedOperation;
use crate::test_repo::histories::{TwoCommits, on_a_branch_with_no_commit, two_commits};
use crate::test_repo::{TestRepository, stage};

const fn stopped_at(commit: CommitId) -> RevertBeginResult {
    RevertBeginResult::Stopped(ConflictStop {
        operation: StoppedOperation::Revert,
        commit,
    })
}

#[test]
fn stages_what_undoes_the_commit_and_answers_the_message_git_wrote() {
    let TwoCommits {
        repository, second, ..
    } = two_commits();

    let begun = start(&repository.repo(), second, on_path);

    let message = format!("Revert \"Second commit\"\n\nThis reverts commit {second}.\n");
    assert_eq!(
        begun,
        Ok(RevertBeginResult::Ready {
            message: Some(message)
        })
    );
    assert_eq!(repository.repo().state(), RepositoryState::Revert);
    assert_eq!(repository.id_of("HEAD"), second);
    assert_eq!(repository.paths_staged_over_head(), ["second.txt"]);
    assert!(!repository.repo_path().join("second.txt").exists());
}

#[test]
fn stops_on_a_conflict() {
    let repository = TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("file.txt", "changed")
        .with_commit("Change")
        .with_file("file.txt", "changed again")
        .with_commit("Later change")
        .build();

    let reverted = start(&repository.repo(), repository.id_of("HEAD~1"), on_path);

    assert_eq!(reverted, Ok(stopped_at(repository.id_of("HEAD~1"))));
}

#[test]
fn stops_on_a_conflict_where_the_branch_has_no_commit() {
    let (repository, change) = on_a_branch_with_no_commit();

    let reverted = start(&repository.repo(), change, on_path);

    assert_eq!(reverted, Ok(stopped_at(change)));
}

#[test]
fn ends_and_says_so_where_head_already_undoes_the_commit() {
    let repository = TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("file.txt", "changed")
        .with_commit("Change")
        .with_file("file.txt", "hello")
        .with_commit("Undo the change by hand")
        .build();
    let before = repository.id_of("HEAD");

    let ended = start(&repository.repo(), repository.id_of("HEAD~1"), on_path).unwrap_err();

    assert_eq!(ended.code, Code::RevertEmpty);
    assert_eq!(repository.repo().state(), RepositoryState::Clean);
    assert_eq!(repository.id_of("HEAD"), before);
}

mod is_refused {
    use super::*;

    #[test]
    fn over_staged_changes_its_commit_would_take() {
        let TwoCommits {
            repository, second, ..
        } = two_commits();
        stage(&repository.repo(), &[("file.txt", "staged edit")]);

        let refused = start(&repository.repo(), second, on_path).unwrap_err();

        assert_eq!(refused.code, Code::StagedChanges);
        assert_eq!(repository.repo().state(), RepositoryState::Clean);
        assert_eq!(repository.staged_content("file.txt"), "staged edit");
    }

    #[test]
    fn over_staged_changes_where_the_branch_has_no_commit() {
        let (repository, change) = on_a_branch_with_no_commit();
        stage(&repository.repo(), &[("new.txt", "new")]);

        let refused = start(&repository.repo(), change, on_path).unwrap_err();

        assert_eq!(refused.code, Code::StagedChanges);
    }

    #[test]
    fn over_what_another_writer_staged_first() {
        let TwoCommits {
            repository, second, ..
        } = two_commits();

        let refused = repository
            .act_while_another_writer_stages("a.txt", || start(&repository.repo(), second, on_path))
            .unwrap_err();

        assert_eq!(refused.code, Code::StagedChanges);
        assert_eq!(repository.repo().state(), RepositoryState::Clean);
        assert_eq!(repository.paths_staged_over_head(), ["a.txt"]);
    }

    #[test]
    fn while_a_merge_is_stopped_on_a_conflict() {
        let repository = TestRepository::builder()
            .with_a_conflict_over("file.txt")
            .build();

        let refused = start(&repository.repo(), repository.id_of("HEAD"), on_path).unwrap_err();

        assert_eq!(refused.code, Code::ConflictInProgress);
        assert_eq!(
            refused.message,
            "Resolve the conflicted files before you revert."
        );
        assert_eq!(repository.repo().state(), RepositoryState::Merge);
    }
}
