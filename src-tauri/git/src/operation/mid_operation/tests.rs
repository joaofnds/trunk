use super::{has_unmerged_paths, is_mid_operation};
use crate::test_repo::histories::one_commit;
use crate::test_repo::stops::{merge_stopped_on_a_conflict, resolve};

#[test]
fn a_conflict_leaves_unmerged_paths() {
    let repository = merge_stopped_on_a_conflict();

    assert!(has_unmerged_paths(&repository.repo()).unwrap());
}

#[test]
fn a_clean_working_tree_has_no_unmerged_paths() {
    assert!(!has_unmerged_paths(&one_commit().repo()).unwrap());
}

#[test]
fn a_repository_at_rest_is_not_mid_operation() {
    assert!(!is_mid_operation(&one_commit().repo()).unwrap());
}

#[test]
fn a_merge_whose_conflicts_are_all_resolved_is_still_mid_operation() {
    let repository = merge_stopped_on_a_conflict();
    resolve(&repository);

    assert!(is_mid_operation(&repository.repo()).unwrap());
}
