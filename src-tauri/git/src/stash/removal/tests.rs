mod saved_stashes;

use git2::Repository;

use super::remove;
use crate::test_repo::{commit_files, fixture};
use saved_stashes::{
    assert_removal_leaves_the_others_in_order, newest_by_ref, save_stash, stashes,
};

#[test]
fn removing_the_newest_stash_leaves_the_others_in_order() {
    assert_removal_leaves_the_others_in_order(0);
}

#[test]
fn removing_a_stash_between_others_leaves_them_in_order() {
    assert_removal_leaves_the_others_in_order(1);
}

#[test]
fn removing_the_oldest_stash_leaves_the_others_in_order() {
    assert_removal_leaves_the_others_in_order(2);
}

#[test]
fn a_linked_worktree_removes_a_stash_saved_in_another() {
    let (_dir, mut repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    let kept = save_stash(&mut repo, "kept");
    let removed = save_stash(&mut repo, "removed");
    let elsewhere = tempfile::tempdir().unwrap();
    let linked = repo
        .worktree("linked", &elsewhere.path().join("linked"), None)
        .unwrap();
    let linked = Repository::open_from_worktree(&linked).unwrap();

    assert!(remove(&linked, removed).unwrap());

    assert_eq!(stashes(&mut repo), [kept]);
}

#[test]
fn removing_the_only_stash_leaves_no_list() {
    let (_dir, mut repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    let only = save_stash(&mut repo, "only");

    assert!(remove(&repo, only).unwrap());

    assert_eq!(stashes(&mut repo), []);
    assert_eq!(newest_by_ref(&repo), None);
}

#[test]
fn a_stash_another_git_already_dropped_is_not_there_to_remove() {
    let (_dir, mut repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    let dropped = save_stash(&mut repo, "dropped");
    repo.stash_drop(0).unwrap();

    assert!(!remove(&repo, dropped).unwrap());
}
