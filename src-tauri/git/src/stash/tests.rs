use git2::Repository;

use super::{drop_applied, list};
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

#[test]
fn a_popped_stash_leaves_the_one_saved_while_it_was_applied() {
    let (_dir, mut repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    let popped = save_stash(&mut repo, "popped");
    let saved_meanwhile = save_stash(&mut repo, "saved meanwhile");

    drop_applied(&mut repo, popped).unwrap();

    assert_eq!(stashes(&mut repo), [saved_meanwhile]);
}

#[test]
fn a_popped_stash_another_git_already_dropped_is_no_error() {
    let (_dir, mut repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    let popped = save_stash(&mut repo, "popped");
    repo.stash_drop(0).unwrap();

    drop_applied(&mut repo, popped).unwrap();

    assert_eq!(stashes(&mut repo), []);
}
