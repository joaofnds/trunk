use super::{ConflictStop, StoppedOperation};
use crate::operation::mid_operation::has_unmerged_paths;
use crate::test_repo::git_that_stops;
use crate::test_repo::histories::{diverged_on_one_file, one_commit};
use crate::test_repo::interrupted::stop_applying_on_a_conflict;
use crate::test_repo::stops::{merge_stopped_on_a_conflict, resolve};

mod of_a_merge {
    use super::*;

    #[test]
    fn names_the_commit_being_merged() {
        let repository = merge_stopped_on_a_conflict();

        let stop = ConflictStop::read(&repository.repo()).unwrap();

        let merge = ConflictStop {
            operation: StoppedOperation::Merge,
            commit: repository.id_of("MERGE_HEAD"),
        };
        assert_eq!(stop, Some(merge));
    }

    #[test]
    fn is_none_once_every_conflict_is_resolved() {
        let repository = merge_stopped_on_a_conflict();
        resolve(&repository);

        let stop = ConflictStop::read(&repository.repo()).unwrap();

        assert_eq!(stop, None);
    }
}

mod of_a_rebase_that_applies_patches {
    use super::*;

    #[test]
    fn names_the_commit_whose_patch_did_not_apply() {
        let repository = one_commit();
        stop_applying_on_a_conflict(repository.repo_path());

        let stop = ConflictStop::read(&repository.repo()).unwrap();

        let rebase = ConflictStop {
            operation: StoppedOperation::Rebase,
            commit: repository.id_of("REBASE_HEAD"),
        };
        assert_eq!(stop, Some(rebase));
    }

    #[test]
    fn is_none_once_every_conflict_is_resolved() {
        let repository = one_commit();
        stop_applying_on_a_conflict(repository.repo_path());
        resolve(&repository);

        let stop = ConflictStop::read(&repository.repo()).unwrap();

        assert_eq!(stop, None);
    }
}

#[test]
fn a_stopped_cherry_pick_is_not_taken_for_a_merge() {
    let repository = diverged_on_one_file();
    git_that_stops(repository.repo_path(), &["cherry-pick", "feature"]);

    let stop = ConflictStop::read(&repository.repo()).unwrap();

    assert_eq!(stop, None);
}

#[test]
fn a_rebase_whose_own_command_left_the_conflicts_is_stopped_on_no_commit() {
    let repository = diverged_on_one_file();
    let applying_feature = "git cherry-pick --no-commit feature";
    git_that_stops(
        repository.repo_path(),
        &["rebase", "--exec", applying_feature, "HEAD~1"],
    );
    let repo = repository.repo();
    assert!(has_unmerged_paths(&repo).unwrap());

    let stop = ConflictStop::read(&repo).unwrap();

    assert_eq!(stop, None);
}
