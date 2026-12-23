//! A capture that remembers the last one against a capture that remembers nothing.

use std::path::Path;
use std::sync::Arc;

use git2::build::CheckoutBuilder;
use git2::{Commit, Oid, Repository};

use super::super::{CommitMemo, capture, capture_remembering};
use super::history::{generated_history, main_tip, signature};
use crate::graph_input::{CapturedGraph, GraphSource};

/// A capture in the committed form, so two captures compare field by field.
fn committed(source: &GraphSource) -> String {
    serde_json::to_string(&CapturedGraph::from_source(source)).unwrap()
}

fn fresh_capture(repo: &mut Repository) -> String {
    committed(&capture(repo).unwrap())
}

fn remembering(repo: &mut Repository, memo: &CommitMemo) -> String {
    committed(&capture_remembering(repo, memo).unwrap())
}

fn commit_on(repo: &Repository, message: &str, parents: &[Oid]) -> Oid {
    let tree_oid = repo.treebuilder(None).unwrap().write().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let parents: Vec<Commit> = parents
        .iter()
        .map(|&oid| repo.find_commit(oid).unwrap())
        .collect();
    let parents: Vec<&Commit> = parents.iter().collect();
    let sig = signature(9_000_000);

    repo.commit(None, &sig, &sig, message, &tree, &parents)
        .unwrap()
}

/// Check out `main` with a file of its own, so the history can stash.
fn on_main_with_a_file(repo: &Repository) {
    repo.set_head("refs/heads/main").unwrap();
    repo.checkout_head(Some(CheckoutBuilder::new().force()))
        .unwrap();
    let workdir = repo.workdir().unwrap();
    std::fs::write(workdir.join("work.txt"), "work").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("work.txt")).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let head = repo.find_commit(main_tip(repo)).unwrap();
    let sig = signature(9_000_000);
    repo.commit(Some("HEAD"), &sig, &sig, "add work", &tree, &[&head])
        .unwrap();
}

fn stash_an_edit(repo: &mut Repository) {
    let workdir = repo.workdir().unwrap().to_owned();
    std::fs::write(workdir.join("work.txt"), "edited").unwrap();
    repo.stash_save(&signature(9_000_100), "an edit", None)
        .unwrap();
}

/// For each generated history: run `prepare`, capture into a memo, run `history_move`,
/// and compare the capture the memo answers with one that remembers nothing.
fn assert_recapture_matches_a_fresh_one(
    prepare: impl Fn(&mut Repository),
    history_move: impl Fn(&mut Repository),
) {
    for seed in 1..=10 {
        let (_directory, mut repo) = generated_history(seed);
        prepare(&mut repo);
        let memo = CommitMemo::default();
        remembering(&mut repo, &memo);

        history_move(&mut repo);
        let recaptured = remembering(&mut repo, &memo);

        assert_eq!(recaptured, fresh_capture(&mut repo), "history seed {seed}");
    }
}

#[test]
fn a_recapture_after_a_commit_matches_a_capture_that_remembers_nothing() {
    assert_recapture_matches_a_fresh_one(
        |_| {},
        |repo| {
            let commit = commit_on(repo, "a new commit", &[main_tip(repo)]);
            repo.reference("refs/heads/main", commit, true, "fixture")
                .unwrap();
        },
    );
}

#[test]
fn a_recapture_after_an_amend_matches_a_capture_that_remembers_nothing() {
    assert_recapture_matches_a_fresh_one(
        |_| {},
        |repo| {
            let parents: Vec<Oid> = repo
                .find_commit(main_tip(repo))
                .unwrap()
                .parent_ids()
                .collect();
            let amended = commit_on(repo, "main's tip, amended", &parents);
            repo.reference("refs/heads/main", amended, true, "fixture")
                .unwrap();
        },
    );
}

#[test]
fn a_recapture_after_a_branch_is_deleted_matches_a_capture_that_remembers_nothing() {
    assert_recapture_matches_a_fresh_one(
        |_| {},
        |repo| {
            repo.find_reference("refs/heads/main")
                .unwrap()
                .delete()
                .unwrap();
        },
    );
}

#[test]
fn a_recapture_after_a_checkout_matches_a_capture_that_remembers_nothing() {
    assert_recapture_matches_a_fresh_one(
        |_| {},
        |repo| {
            let parent = repo.find_commit(main_tip(repo)).unwrap().parent_id(0);
            repo.set_head_detached(parent.unwrap_or_else(|_| main_tip(repo)))
                .unwrap();
        },
    );
}

#[test]
fn a_recapture_after_a_fetch_matches_a_capture_that_remembers_nothing() {
    assert_recapture_matches_a_fresh_one(
        |_| {},
        |repo| {
            let fetched = commit_on(repo, "a fetched commit", &[main_tip(repo)]);
            repo.reference("refs/remotes/origin/fetched", fetched, true, "fixture")
                .unwrap();
        },
    );
}

#[test]
fn a_recapture_after_a_stash_matches_a_capture_that_remembers_nothing() {
    assert_recapture_matches_a_fresh_one(|repo| on_main_with_a_file(repo), stash_an_edit);
}

#[test]
fn a_recapture_after_a_stash_pop_matches_a_capture_that_remembers_nothing() {
    assert_recapture_matches_a_fresh_one(
        |repo| {
            on_main_with_a_file(repo);
            stash_an_edit(repo);
        },
        |repo| repo.stash_pop(0, None).unwrap(),
    );
}

#[test]
fn a_recapture_answers_the_commits_it_has_seen_from_what_it_read_before() {
    let (_directory, mut repo) = generated_history(7);
    let memo = CommitMemo::default();
    let before = capture_remembering(&mut repo, &memo).unwrap();
    let commit = commit_on(&repo, "a new commit", &[main_tip(&repo)]);
    repo.reference("refs/heads/main", commit, true, "fixture")
        .unwrap();

    let after = capture_remembering(&mut repo, &memo).unwrap();

    for (oid, facts) in &before.commits {
        assert!(
            Arc::ptr_eq(facts, &after.commits[oid]),
            "{oid} was read again"
        );
    }
}

#[test]
fn a_shallow_boundary_moving_drops_what_the_last_capture_read() {
    for seed in 1..=20 {
        let (directory, mut repo) = generated_history(seed);
        let memo = CommitMemo::default();
        remembering(&mut repo, &memo);
        let boundary = repo
            .find_commit(main_tip(&repo))
            .unwrap()
            .parent_id(0)
            .unwrap();
        std::fs::write(
            directory.path().join(".git/shallow"),
            format!("{boundary}\n"),
        )
        .unwrap();
        let mut repo = Repository::open(directory.path()).unwrap();

        let shallow = remembering(&mut repo, &memo);

        assert_eq!(shallow, fresh_capture(&mut repo), "history seed {seed}");
    }
}

/// libgit2 reads `shallow` as a handle opens, so a handle opened before the file went
/// still parses the boundary commit as parentless.
#[test]
fn a_shallow_boundary_gone_before_the_capture_is_gone_from_it_and_from_the_next() {
    for seed in 1..=20 {
        let (directory, repo) = generated_history(seed);
        let boundary = repo
            .find_commit(main_tip(&repo))
            .unwrap()
            .parent_id(0)
            .unwrap();
        let shallow = directory.path().join(".git/shallow");
        std::fs::write(&shallow, format!("{boundary}\n")).unwrap();
        let mut opened_while_shallow = Repository::open(directory.path()).unwrap();
        std::fs::remove_file(&shallow).unwrap();
        let memo = CommitMemo::default();

        let first = remembering(&mut opened_while_shallow, &memo);
        let mut repo = Repository::open(directory.path()).unwrap();
        let next = remembering(&mut repo, &memo);

        let full = fresh_capture(&mut repo);
        assert_eq!(first, full, "history seed {seed}, first");
        assert_eq!(next, full, "history seed {seed}, next");
    }
}
