use git2::RepositoryState;

use super::*;
use crate::git_process::on_path;
use crate::operation::conflict_stop::{ConflictStop, StoppedOperation};
use crate::test_repo::histories::{diverged, diverged_on_one_file};
use crate::test_repo::{TestRepository, stage_path};

fn pick_feature(repository: &TestRepository) -> Result<Outcome, TrunkError> {
    start(&repository.repo(), repository.id_of("feature"), on_path)
}

/// `feature` and `main`, the branch HEAD is on, made the same change.
fn with_the_same_change_on_both() -> TestRepository {
    TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "changed")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "changed")
        .with_commit("Same change on main")
        .build()
}

#[test]
fn puts_the_commit_on_top_of_head() {
    let repository = diverged();
    let before = repository.id_of("HEAD");

    pick_feature(&repository).unwrap();

    let made = repository.commit_at("HEAD");
    assert_eq!(made.summary, "Feature commit");
    assert_eq!(made.parents, [before]);
    repository.assert_head_has_file("feature.txt");
}

#[test]
fn does_not_wait_for_a_process_its_hook_left_running() {
    let repository = diverged();
    let left_running = repository.install_hook_leaving_a_process_running("post-commit");

    let picked = pick_feature(&repository);

    left_running.release();
    picked.unwrap();
    assert_eq!(repository.commit_at("HEAD").summary, "Feature commit");
}

#[test]
fn stops_on_a_conflict() {
    let repository = diverged_on_one_file();
    let before = repository.id_of("HEAD");

    let picked = pick_feature(&repository);

    let stop = ConflictStop {
        operation: StoppedOperation::CherryPick,
        commit: repository.id_of("feature"),
    };
    assert_eq!(picked, Ok(Outcome::Stopped(stop)));
    assert_eq!(repository.repo().state(), RepositoryState::CherryPick);
    assert_eq!(repository.id_of("HEAD"), before);
}

mod of_a_change_head_already_has {
    use super::*;

    #[test]
    fn ends_and_says_so() {
        let repository = with_the_same_change_on_both();
        let before = repository.id_of("HEAD");

        let ended = pick_feature(&repository).unwrap_err();

        assert_eq!(ended.code, Code::CherryPickEmpty);
        assert_eq!(repository.repo().state(), RepositoryState::Clean);
        assert_eq!(repository.id_of("HEAD"), before);
    }

    #[test]
    fn has_ended_before_another_writer_gets_the_repository() {
        let repository = with_the_same_change_on_both();
        repository.write("a.txt", "a");

        repository
            .act_then_another_writer_at_release(
                |repo| stage_path(repo, "a.txt"),
                || pick_feature(&repository),
            )
            .unwrap_err();

        assert_eq!(repository.paths_staged_over_head(), ["a.txt"]);
    }
}

mod is_refused {
    use super::*;

    #[test]
    fn while_a_merge_is_stopped_on_a_conflict() {
        let repository = TestRepository::builder()
            .with_a_conflict_over("file.txt")
            .build();

        let refused = pick_feature(&repository).unwrap_err();

        assert_eq!(refused.code, Code::ConflictInProgress);
        assert_eq!(
            refused.message,
            "Resolve the conflicted files before you cherry-pick."
        );
        assert_eq!(repository.repo().state(), RepositoryState::Merge);
    }

    #[test]
    fn over_what_another_writer_staged_first() {
        let repository = diverged();
        let before = repository.id_of("HEAD");

        let refused = repository
            .act_while_another_writer_stages("a.txt", || pick_feature(&repository))
            .unwrap_err();

        assert_eq!(refused.code, Code::CherryPickError);
        assert_eq!(repository.id_of("HEAD"), before);
        assert_eq!(repository.paths_staged_over_head(), ["a.txt"]);
    }
}
