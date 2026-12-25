use git2::Repository;

use super::{list, remove};
use crate::commit_id::CommitId;
use crate::test_repo::{by, commit_files, fixture, stage};

/// Saves a stash as another git does, and hands back its id.
fn save_stash(repo: &mut Repository, content: &str) -> CommitId {
    stage(repo, &[("a", content)]);

    repo.stash_save(&by("Another", 0), content, None)
        .unwrap()
        .into()
}

fn stashes(repo: &mut Repository) -> Vec<CommitId> {
    list(repo)
        .unwrap()
        .into_iter()
        .map(|stash| stash.oid)
        .collect()
}

/// What `refs/stash` names, which is the stash git takes for the newest.
fn newest_by_ref(repo: &Repository) -> Option<CommitId> {
    repo.refname_to_id("refs/stash").ok().map(CommitId::from)
}

/// Removes the stash at `position` of three, and checks what is left.
fn assert_removal_leaves_the_others_in_order(position: usize) {
    let (_dir, mut repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    for content in ["oldest", "middle", "newest"] {
        save_stash(&mut repo, content);
    }
    let mut left = stashes(&mut repo);
    let removed = left.remove(position);

    assert!(remove(&repo, removed).unwrap());

    assert_eq!(stashes(&mut repo), left);
    assert_eq!(newest_by_ref(&repo), Some(left[0]));
}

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
