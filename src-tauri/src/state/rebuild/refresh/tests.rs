mod boundaries;

use std::sync::{Arc, mpsc};

use trunk_git::error::Code;

use super::*;
use crate::repo_path::RepoPath;
use crate::repo_path::fixture::REPO;
use crate::state::fixture::{activity, cache_of, capture_repository, tagged_graph};
use crate::state::{GraphCache, PublishedGraphs, RefVisibilityState};
use boundaries::history_expands_after_boundary_removal;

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
    let cache = PublishedGraphs::new(GraphCache::default());
    cache.open_session(&REPO);
    let old_session = cache.session(&REPO).unwrap();
    cache.forget(&REPO);
    cache.open_session(&REPO);
    let previous = tagged_graph("7");
    cache.graphs.lock().unwrap().insert(&REPO, previous.clone());
    let visibility = RefVisibilityState::default();

    let result = tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), &cache, &visibility).reconcile_refs_in_session(
            old_session,
            OpenRepo::new(repo.workdir().unwrap().to_path_buf()),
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
    let (observed, was_observed) = mpsc::channel();
    let (resume, resumed) = mpsc::channel();
    cache.hold_next_refresh_observation(observed, resumed);
    let refresh = std::thread::spawn({
        let (cache, path) = (Arc::clone(&cache), path.clone());
        let repository = OpenRepo::new(directory.path().to_owned());
        move || {
            tauri::async_runtime::block_on(
                GraphRebuild::new(activity(), &cache, &RefVisibilityState::default())
                    .refresh_worktree_in_session(cache.session(&path).unwrap(), repository),
            )
        }
    });
    was_observed.recv().unwrap();
    std::fs::write(directory.path().join("racing.txt"), "saved since").unwrap();
    cache.invalidate(&path);
    resume.send(()).unwrap();

    let refused = refresh.join().unwrap().unwrap_err();

    let shown = cache.versioned(&path).unwrap();
    assert_eq!(refused.code, Code::GraphChanged);
    assert_eq!(shown.revision, revision);
    assert_eq!(cache.checked_revision(&path), None);
}
