use std::fs;

use super::fixture::{stash_staged, stashes};
use crate::error::Code;
use crate::stash::{Stash, drop};
use crate::test_repo::histories::one_commit;

#[test]
fn removes_the_entry_and_brings_nothing_back() {
    let repository = one_commit();
    let stash = stash_staged(&repository, &[("new.txt", "stashed")]);

    drop(&mut repository.repo(), stash).unwrap();

    assert_eq!(stashes(&repository), []);
    assert!(!fs::exists(repository.repo_path().join("new.txt")).unwrap());
}

#[test]
fn removes_the_stash_that_was_picked_after_another_renumbered_it() {
    let repository = one_commit();
    let picked = stash_staged(&repository, &[("picked.txt", "picked")]);
    let kept = stash_staged(&repository, &[("kept.txt", "kept")]);
    let newer = stash_staged(&repository, &[("newer.txt", "newer")]);

    drop(&mut repository.repo(), picked).unwrap();

    let left: Vec<_> = stashes(&repository)
        .into_iter()
        .map(|Stash { oid, .. }| oid)
        .collect();
    assert_eq!(left, [newer, kept]);
}

#[test]
fn refuses_a_stash_that_is_already_gone() {
    let repository = one_commit();
    let stash = stash_staged(&repository, &[("new.txt", "stashed")]);
    drop(&mut repository.repo(), stash).unwrap();

    let refused = drop(&mut repository.repo(), stash).unwrap_err();

    assert_eq!(refused.code, Code::StashNotFound);
}
