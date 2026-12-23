mod history;
mod recapture;
mod walk;

use super::*;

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
