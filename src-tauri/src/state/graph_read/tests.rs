use super::*;
use crate::state::fixture::{author, capture_repository, read_while_refs_move};

#[test]
fn a_capture_retries_until_refs_stop_changing() {
    let (_directory, mut repo) = capture_repository();
    let mut attempts = 0;

    let read = read_graph_with_capture(&mut repo, |repo| {
        attempts += 1;
        let source = trunk_git::graph::capture(repo)?;
        if attempts < 3 {
            repo.reference(
                &format!("refs/heads/change-{attempts}"),
                repo.head()?.target().unwrap(),
                false,
                "fixture",
            )?;
        }
        Ok(source)
    })
    .unwrap();

    assert_eq!(attempts, 3);
    assert!(!read.changed);
    assert!(read.ref_state.is_some());
    assert!(
        read.refs
            .values()
            .flatten()
            .any(|label| label.name == "refs/heads/change-2")
    );
}

#[test]
fn a_late_ref_change_is_rechecked_after_the_worktree_observation() {
    let (_directory, mut repo) = capture_repository();
    let mut observations = 0;

    let read = read_graph_with_capture(&mut repo, |repo| {
        trunk_git::graph::capture_with_worktree_observation(repo, |repo| {
            observations += 1;
            if observations == 1 {
                std::fs::write(repo.workdir().unwrap().join("late.txt"), "late work").unwrap();
                repo.reference(
                    "refs/heads/late",
                    repo.head().unwrap().target().unwrap(),
                    false,
                    "fixture",
                )
                .unwrap();
            }
            trunk_git::status::worktree_dirty(repo)
        })
    })
    .unwrap();

    assert_eq!(observations, 2);
    assert!(!read.changed);
    assert!(read.ref_state.is_some());
    assert!(read.placement.worktree_dirty);
    assert!(
        read.refs
            .values()
            .flatten()
            .any(|label| label.name == "refs/heads/late")
    );
}

#[test]
fn a_changed_fetch_mapping_retries_with_the_current_upstream() {
    let (_directory, mut repo) = capture_repository();
    let initial = repo.head().unwrap().target().unwrap();
    let tree = repo.find_commit(initial).unwrap().tree().unwrap();
    let signature = author(2_000);
    let upstream = repo
        .commit(
            None,
            &signature,
            &signature,
            "upstream",
            &tree,
            &[&repo.find_commit(initial).unwrap()],
        )
        .unwrap();
    drop(tree);
    repo.remote("origin", "file:///unused-fixture-remote")
        .unwrap();
    repo.reference("refs/remotes/origin/main", initial, false, "fixture")
        .unwrap();
    repo.reference("refs/remotes/alternate/main", upstream, false, "fixture")
        .unwrap();
    let mut config = repo.config().unwrap();
    config.set_str("branch.main.remote", "origin").unwrap();
    config
        .set_str("branch.main.merge", "refs/heads/main")
        .unwrap();
    let mut attempts = 0;

    let read = read_graph_with_capture(&mut repo, |repo| {
        attempts += 1;
        let source = trunk_git::graph::capture(repo)?;
        config.set_str(
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/alternate/*",
        )?;
        Ok(source)
    })
    .unwrap();

    assert_eq!(attempts, 2);
    assert!(!read.changed);
    assert!(read.ref_state.is_some());
    assert_eq!(read.placement.tracked_upstream, Some(upstream));
}

#[test]
fn a_reference_change_during_capture_is_never_stamped_as_current() {
    let temp = tempfile::tempdir().unwrap();
    let mut repo = git2::Repository::init_bare(temp.path()).unwrap();
    let tree_oid = repo.treebuilder(None).unwrap().write().unwrap();
    let signature = git2::Signature::now("Test", "test@example.com").unwrap();
    let oid = repo
        .commit(
            Some("refs/heads/main"),
            &signature,
            &signature,
            "Initial",
            &repo.find_tree(tree_oid).unwrap(),
            &[],
        )
        .unwrap();
    repo.set_head("refs/heads/main").unwrap();
    let before = crate::ref_state::RefState::read(&repo).unwrap();
    let source = trunk_git::graph::capture(&mut repo).unwrap();
    repo.reference("refs/remotes/origin/main", oid, true, "fetch")
        .unwrap();
    let after = crate::ref_state::RefState::read(&repo).unwrap();

    let read = GraphRead::checked(source, before, after);

    assert!(read.changed);
    assert!(read.ref_state.is_none());
}

#[test]
fn a_capture_the_refs_moved_under_lays_out_no_graph() {
    let (_directory, repo) = capture_repository();
    let read = read_while_refs_move(repo).unwrap();

    let refused = read.laid_out(RefVisibility::default()).unwrap_err();

    assert_eq!(refused.code, Code::GraphChanged);
}
