//! The walk against libgit2's own, over generated histories.

use git2::{ErrorCode, Oid, Repository, Sort};

use super::super::{WalkedCommit, walk_order, walk_tips};
use super::history::{generated_history, main_tip, signature, walk_history};
use crate::error::Code;

fn libgit2_order(repo: &Repository, stashes: &[Oid]) -> Vec<Oid> {
    let mut revwalk = repo.revwalk().unwrap();
    revwalk.push_glob("refs/heads").unwrap();
    revwalk.push_glob("refs/remotes").unwrap();
    revwalk.push_glob("refs/tags").unwrap();
    for &stash in stashes {
        revwalk.push(stash).unwrap();
    }
    revwalk.set_sorting(Sort::TIME | Sort::TOPOLOGICAL).unwrap();
    revwalk.collect::<Result<Vec<_>, _>>().unwrap()
}

fn ported_order(repo: &Repository, stashes: &[Oid]) -> Vec<Oid> {
    let tips = walk_tips(repo, stashes).unwrap();
    walk_order(&tips, |oid| {
        let commit = WalkedCommit::read(repo, oid)?;
        Ok((commit.parents.clone(), commit.committer_time))
    })
    .unwrap()
}

#[test]
fn the_walk_orders_commits_as_libgit2s_topological_time_walk_does() {
    for seed in 1..=100 {
        let (_directory, repo) = walk_history(seed);

        let ported = ported_order(&repo, &[]);

        assert_eq!(ported, libgit2_order(&repo, &[]), "history seed {seed}");
    }
}

#[test]
fn the_walk_starts_from_the_same_tips_as_libgit2s_globs_and_pushes() {
    for seed in 1..=40 {
        let (_directory, repo) = walk_history(seed);
        let main = main_tip(&repo);
        let head = repo.find_commit(main).unwrap();
        let tree = head.tree().unwrap();
        let blob = repo.blob(b"not a commit").unwrap();
        let off_ref = |message: &str, seconds: i64| {
            let sig = signature(seconds);
            repo.commit(None, &sig, &sig, message, &tree, &[&head])
                .unwrap()
        };
        let stashes = [off_ref("stash a", 1_000_000), off_ref("stash b", 9_000_000)];
        repo.tag_lightweight("on-a-tree", tree.as_object(), true)
            .unwrap();
        repo.tag(
            "annotated-tree",
            tree.as_object(),
            &signature(1),
            "tree",
            true,
        )
        .unwrap();
        repo.tag_lightweight("on-a-blob", &repo.find_object(blob, None).unwrap(), true)
            .unwrap();
        repo.reference("refs/heads/feature/deep/x", main, true, "fixture")
            .unwrap();
        repo.reference("refs/remotes/origin/main", main, true, "fixture")
            .unwrap();
        repo.reference_symbolic(
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
            true,
            "fixture",
        )
        .unwrap();
        repo.reference_symbolic("refs/heads/to-nowhere", "refs/heads/gone", true, "fixture")
            .unwrap();
        let ported = ported_order(&repo, &stashes);

        assert_eq!(
            ported,
            libgit2_order(&repo, &stashes),
            "history seed {seed}"
        );
    }
}

#[test]
fn a_branch_naming_a_missing_object_fails_the_walk_as_it_fails_libgit2s() {
    let (directory, repo) = generated_history(1);
    std::fs::write(
        directory.path().join(".git/refs/heads/missing"),
        "0123456789abcdef0123456789abcdef01234567\n",
    )
    .unwrap();

    let ported = walk_tips(&repo, &[]).map_err(|error| error.code);

    let mut revwalk = repo.revwalk().unwrap();
    let libgit2 = revwalk
        .push_glob("refs/heads")
        .map_err(|error| error.code());
    assert_eq!(libgit2, Err(ErrorCode::NotFound));
    assert_eq!(ported, Err(Code::GitNotFound));
}

#[test]
fn the_walk_stops_at_a_shallow_boundary_as_libgit2s_walk_does() {
    for seed in 1..=40 {
        let (directory, repo) = generated_history(seed);
        let main = main_tip(&repo);
        let boundary = repo.find_commit(main).unwrap().parent_id(0).unwrap();
        std::fs::write(
            directory.path().join(".git/shallow"),
            format!("{boundary}\n"),
        )
        .unwrap();
        let repo = Repository::open(directory.path()).unwrap();

        let ported = ported_order(&repo, &[]);

        assert_eq!(ported, libgit2_order(&repo, &[]), "history seed {seed}");
    }
}
