use trunk_lib::commands::review::sweep_once;
use trunk_lib::state::SweptRepos;

use crate::reviews::fixtures::stored::Stored;

#[test]
fn opening_the_panel_reclaims_a_pin_whose_thread_is_gone() {
    let repo = Stored::new();
    let stranded = repo.snapshot_no_thread_is_left_on();
    let pinned_before = repo.is_pinned(stranded);

    sweep_once(&repo.store, &repo.canonical, &SweptRepos::default());

    assert!(pinned_before);
    assert!(!repo.is_pinned(stranded));
}

#[test]
fn a_repository_already_swept_is_not_swept_again() {
    let repo = Stored::new();
    let swept = SweptRepos::default();
    sweep_once(&repo.store, &repo.canonical, &swept);
    let garbage = repo.snapshot_no_thread_is_left_on();

    sweep_once(&repo.store, &repo.canonical, &swept);

    assert!(repo.is_pinned(garbage));
}

#[test]
fn a_review_is_deleted_where_the_sweep_after_it_fails() {
    let repo = Stored::new();
    repo.comment(repo.snapshot("edited"));
    let review = repo.reviews().remove(0).id;
    let driver = repo.context.review();
    std::fs::remove_dir_all(repo.context.repo_path().join(".git")).unwrap();

    driver.delete_review(&review).unwrap();

    assert_eq!(repo.reviews().len(), 0);
}
