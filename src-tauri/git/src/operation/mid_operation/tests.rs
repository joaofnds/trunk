use super::has_unmerged_paths;
use crate::test_repo::TestRepository;
use crate::test_repo::histories::one_commit;

#[test]
fn a_conflict_leaves_unmerged_paths() {
    let repository = TestRepository::builder()
        .with_a_conflict_over("file.txt")
        .build();

    assert!(has_unmerged_paths(&repository.repo()).unwrap());
}

#[test]
fn a_clean_working_tree_has_no_unmerged_paths() {
    assert!(!has_unmerged_paths(&one_commit().repo()).unwrap());
}
