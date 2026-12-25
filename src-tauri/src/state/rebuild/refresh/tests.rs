use std::sync::{Arc, mpsc};

use super::*;
use crate::repo_path::RepoPath;
use crate::repo_path::fixture::REPO;
use crate::state::fixture::{activity, author, cache_of, capture_repository, tagged_graph};
use crate::state::{CommitCache, GraphCache, RefVisibilityState};

/// Commits onto HEAD, then has `metadata` hide the new commit's parent.
fn commit_behind_a_boundary(repo: &git2::Repository, metadata: &str) {
    let parent = repo.head().unwrap().peel_to_commit().unwrap();
    let author = author(2_000);
    let tree = parent.tree().unwrap();
    let tip = repo
        .commit(Some("HEAD"), &author, &author, "tip", &tree, &[&parent])
        .unwrap();
    let boundary = repo.path().join(metadata);
    std::fs::create_dir_all(boundary.parent().unwrap()).unwrap();
    std::fs::write(boundary, format!("{tip}\n")).unwrap();
}

fn history_expands_after_boundary_removal(metadata: &str) {
    let (directory, repo) = capture_repository();
    let path = RepoPath::from(directory.path().to_str().unwrap());
    commit_behind_a_boundary(&repo, metadata);
    let boundary = repo.path().join(metadata);
    let cache = cache_of(git2::Repository::open(directory.path()).unwrap(), &path);
    assert_eq!(cache.snapshot(&path).unwrap().oids().len(), 1);
    std::fs::remove_file(boundary).unwrap();
    cache.invalidate(&path);
    let session = cache.session_id(&path).unwrap();

    let refreshed = tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), &cache, &RefVisibilityState::default())
            .refresh_worktree_in_session(path, OpenRepo::new(directory.path().to_owned()), session),
    )
    .unwrap();

    assert_eq!(
        refreshed.oids().len(),
        2,
        "removing a boundary must expose the ancestor"
    );
}

#[test]
fn removing_shallow_boundaries_refreshes_history_without_a_ref_move() {
    history_expands_after_boundary_removal("shallow");
}

#[test]
fn removing_grafts_refreshes_history_without_a_ref_move() {
    history_expands_after_boundary_removal("info/grafts");
}

#[test]
fn an_old_remote_job_cannot_begin_ref_reconciliation_for_a_reopened_session() {
    let (_directory, repo) = capture_repository();
    let cache = CommitCache::new(GraphCache::default());
    cache.open_session(&REPO);
    let old_session = cache.session_id(&REPO).unwrap();
    cache.forget(&REPO);
    cache.open_session(&REPO);
    let previous = tagged_graph("7");
    cache.graphs.lock().unwrap().insert(&REPO, previous.clone());
    let visibility = RefVisibilityState::default();

    let result = tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), &cache, &visibility).reconcile_refs_in_session(
            REPO.clone(),
            OpenRepo::new(repo.workdir().unwrap().to_path_buf()),
            old_session,
        ),
    );

    assert_eq!(result.err().unwrap().code, Code::NotOpen);
    assert!(cache.snapshot(&REPO).unwrap().same_capture_as(&previous));
}

#[test]
fn a_worktree_refresh_rejects_a_write_after_its_observation() {
    let (directory, repo) = capture_repository();
    let path = RepoPath::from(directory.path().to_str().unwrap());
    let cache = Arc::new(cache_of(repo, &path));
    let revision = cache.checked_revision(&path).unwrap();
    let session = cache.session_id(&path).unwrap();
    let (observed, was_observed) = mpsc::channel();
    let (resume, resumed) = mpsc::channel();
    cache.hold_next_refresh_observation(observed, resumed);
    let refresh = std::thread::spawn({
        let (cache, path) = (Arc::clone(&cache), path.clone());
        let repository = OpenRepo::new(directory.path().to_owned());
        move || {
            tauri::async_runtime::block_on(
                GraphRebuild::new(activity(), &cache, &RefVisibilityState::default())
                    .refresh_worktree_in_session(path, repository, session),
            )
        }
    });
    was_observed.recv().unwrap();
    std::fs::write(directory.path().join("racing.txt"), "saved since").unwrap();
    cache.invalidate(&path);
    resume.send(()).unwrap();

    let refused = refresh.join().unwrap().unwrap_err();

    let version = cache.read_versioned(&path, None, |_, version| version);
    assert_eq!(refused.code, Code::GraphChanged);
    assert_eq!(version.unwrap().revision, revision);
    assert_eq!(cache.checked_revision(&path), None);
}
