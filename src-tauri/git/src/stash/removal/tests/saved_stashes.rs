use git2::Repository;

use crate::commit_id::CommitId;
use crate::stash::list;
use crate::stash::removal::remove;
use crate::test_repo::{by, commit_files, fixture, stage};

pub(super) fn save_stash(repo: &mut Repository, content: &str) -> CommitId {
    stage(repo, &[("a", content)]);

    repo.stash_save(&by("Another", 0), content, None)
        .unwrap()
        .into()
}

pub(super) fn stashes(repo: &mut Repository) -> Vec<CommitId> {
    list(repo)
        .unwrap()
        .into_iter()
        .map(|stash| stash.oid)
        .collect()
}

pub(super) fn newest_by_ref(repo: &Repository) -> Option<CommitId> {
    repo.refname_to_id("refs/stash").ok().map(CommitId::from)
}

pub(super) fn assert_removal_leaves_the_others_in_order(position: usize) {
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
