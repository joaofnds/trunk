mod colors;
mod dirtiness;
mod fidelity;
mod head_lane;
mod history;
mod merges;
mod paging;
mod recapture;
mod rows;
mod rule_inputs;
mod shapes;
mod stash_lanes;
mod stash_rows;
mod unreadable_stashes;
mod walk;

use super::*;
use crate::graph_input::RefVisibility;

#[test]
fn capture_observes_worktree_after_refs() {
    let directory = tempfile::tempdir().unwrap();
    let mut repo = git2::Repository::init(directory.path()).unwrap();
    let config = git2::Config::open(&repo.path().join("config")).unwrap();
    repo.set_config(&config).unwrap();
    let tree_oid = repo.treebuilder(None).unwrap().write().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let signature = git2::Signature::new(
        "Fixture",
        "fixture@example.invalid",
        &git2::Time::new(1_000, 0),
    )
    .unwrap();
    let oid = repo
        .commit(
            Some("refs/heads/main"),
            &signature,
            &signature,
            "initial",
            &tree,
            &[],
        )
        .unwrap();
    drop(tree);
    repo.set_head("refs/heads/main").unwrap();

    let captured = capture_with_worktree_reader(&mut repo, &CommitMemo::default(), |repo| {
        std::fs::write(repo.workdir().unwrap().join("late.txt"), "late work").unwrap();
        repo.reference("refs/heads/late", oid, false, "fixture")
            .unwrap();
        crate::status::worktree_dirty(repo)
    })
    .unwrap();

    assert!(captured.placement.worktree_dirty);
    assert!(
        captured
            .refs
            .values()
            .flatten()
            .all(|label| label.name != "refs/heads/late")
    );
    assert!(repo.find_reference("refs/heads/late").is_ok());
}

/// `open_repo` walks bare repositories too, since `validate_and_open` only remaps the error, so
/// `workdir()` is not always `Some`. `repo.statuses()` refuses to run against one, and the
/// walk must survive that rather than propagate it.
#[test]
fn snapshot_on_bare_repo_does_not_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut repo = git2::Repository::init_bare(dir.path()).unwrap();

    let result = snapshot(&mut repo, &RefVisibility::default()).map(|s| s.layout());

    assert!(result.is_ok(), "bare repo walk failed: {:?}", result.err());
}
