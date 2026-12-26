use std::fs;

use git2::Repository;

use super::fixture::{newest, stash_staged, stashes};
use crate::stash::{apply, pop, save_staged};
use crate::test_repo::histories::one_commit;
use crate::test_repo::{TestRepository, by, stage, unstage_everything};

fn stash_as_another_git(repo: &mut Repository) {
    stage(repo, &[("saved.txt", "saved.txt")]);
    repo.stash_save(&by("Leo", 100), "saved meanwhile", None)
        .unwrap();
}

fn assert_only_the_stash_saved_meanwhile_is_left(repository: &TestRepository) {
    let messages: Vec<_> = stashes(repository)
        .into_iter()
        .map(|stash| stash.message)
        .collect();

    assert_eq!(messages, ["On main: saved meanwhile"]);
}

#[test]
fn saving_takes_the_file_it_stages_into_the_stash() {
    let repository = one_commit();
    stage(&repository.repo(), &[("stashed.txt", "stashed")]);

    repository
        .act_while_another_writer_stages("a.txt", || save_staged(&repository.repo(), "wip"))
        .unwrap();

    assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
    repository.assert_stash_content(newest(&repository), "a.txt", "a.txt");
}

#[test]
fn applying_keeps_the_file_it_stages() {
    let repository = one_commit();
    let stash = stash_staged(&repository, &[("stashed.txt", "stashed")]);

    repository
        .act_while_another_writer_stages("a.txt", || apply(&mut repository.repo(), stash))
        .unwrap();

    assert_eq!(
        repository.paths_staged_over_head(),
        ["a.txt", "stashed.txt"]
    );
}

#[test]
fn applying_leaves_the_index_it_wrote_to_the_next_writer() {
    let repository = one_commit();
    let stash = stash_staged(&repository, &[("stashed.txt", "stashed")]);

    repository
        .act_then_another_writer_at_release(
            |repo| unstage_everything(repo),
            || apply(&mut repository.repo(), stash),
        )
        .unwrap();

    assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
}

#[test]
fn popping_takes_the_picked_stash_when_another_is_saved_while_it_waits() {
    let repository = one_commit();
    let picked = stash_staged(&repository, &[("picked.txt", "picked")]);

    repository
        .act_while_another_writer(
            |_| (),
            |repo, ()| stash_as_another_git(repo),
            || pop(&mut repository.repo(), picked),
        )
        .unwrap();

    repository.assert_file_content("picked.txt", "picked");
    assert!(!fs::exists(repository.repo_path().join("saved.txt")).unwrap());
    assert_only_the_stash_saved_meanwhile_is_left(&repository);
}

#[test]
fn popping_drops_the_picked_stash_when_another_is_saved_right_after_it_applies() {
    let repository = one_commit();
    let picked = stash_staged(&repository, &[("picked.txt", "picked")]);

    repository
        .act_then_another_writer_at_release(stash_as_another_git, || {
            pop(&mut repository.repo(), picked)
        })
        .unwrap();

    assert_only_the_stash_saved_meanwhile_is_left(&repository);
}
