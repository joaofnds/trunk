use super::has_unmerged_paths;
use crate::test_repo::histories::one_commit;
use crate::test_repo::stops::merge_stopped_on_a_conflict;

#[test]
fn a_conflict_leaves_unmerged_paths() {
    let repository = merge_stopped_on_a_conflict();

    assert!(has_unmerged_paths(&repository.repo()).unwrap());
}

#[test]
fn a_clean_working_tree_has_no_unmerged_paths() {
    assert!(!has_unmerged_paths(&one_commit().repo()).unwrap());
}
