use git2::Repository;

use crate::index_change::change_index_in_turn;
use crate::stash::save::{Stashed, staged_tree, unstage_what_was_stashed};

pub(super) fn unstage_after(repo: &Repository, another_git: impl Fn(&Repository)) {
    let head = repo.head().unwrap().peel_to_tree().unwrap();
    let stashed = staged_tree(repo, &head).unwrap();
    another_git(&Repository::open(repo.path()).unwrap());

    change_index_in_turn(repo, |index| {
        unstage_what_was_stashed(
            repo,
            index,
            Stashed {
                head: &head,
                staged: &stashed,
            },
        )
    })
    .unwrap();
}
