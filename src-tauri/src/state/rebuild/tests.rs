mod queued;

use std::sync::Arc;

use trunk_git::error::Code;
use trunk_git::graph_input::{GraphSource, RefVisibility};

use super::*;
use crate::repo_path::fixture::REPO;
use crate::state::GraphCache;
use crate::state::fixture::{
    HeldRebuild, activity, cache_holding, capture_repository, oid, read_undisturbed,
    read_while_refs_move, tagged_graph, two_root_source_with_topic_tip,
};

#[test]
fn a_rebuild_lays_out_under_the_visibility_set_for_the_path() {
    let cache = PublishedGraphs::new(GraphCache::default());
    let ref_visibility = RefVisibilityState::default();
    let mut hidden = RefVisibility::default();
    hidden.hidden_refs.insert("refs/heads/topic".to_owned());
    ref_visibility.set(REPO.clone(), hidden.clone());
    let rebuild = GraphRebuild::new(activity(), &cache, &ref_visibility);

    tauri::async_runtime::block_on(rebuild.rebuild(REPO.clone(), || {
        Ok(read_undisturbed(two_root_source_with_topic_tip()))
    }))
    .unwrap();

    let snapshot = cache.snapshot(&REPO).unwrap();
    assert_eq!(snapshot.visibility(), &hidden);
    assert_eq!(
        snapshot.layout().commits.len(),
        1,
        "hiding topic's only ref must drop its unreachable commit from the layout"
    );
    assert_eq!(snapshot.layout().commits[0].oid, oid(1).into());
}

#[test]
fn another_repos_graph_refreshed_mid_rebuild_is_not_rolled_back() {
    let (walked, other) = (RepoPath::from("/repo/a"), RepoPath::from("/repo/b"));
    let concurrently_refreshed = other.clone();
    let cache = Arc::new(PublishedGraphs::new(GraphCache::default()));
    cache
        .graphs
        .lock()
        .unwrap()
        .insert(&other, tagged_graph("1"));
    let ref_visibility = RefVisibilityState::default();
    ref_visibility.set(walked.clone(), tagged_graph("1").visibility().clone());
    let rebuild = GraphRebuild::new(activity(), &cache, &ref_visibility);
    let concurrent_cache = Arc::clone(&cache);

    tauri::async_runtime::block_on(rebuild.rebuild(walked.clone(), move || {
        concurrent_cache
            .graphs
            .lock()
            .unwrap()
            .insert(&concurrently_refreshed, tagged_graph("9"));
        Ok(read_undisturbed(GraphSource::default()))
    }))
    .unwrap();

    let cached = cache.graphs.lock().unwrap();
    assert_eq!(
        cached.get(&walked).unwrap().visibility(),
        tagged_graph("1").visibility()
    );
    assert_eq!(
        cached.get(&other).unwrap().visibility(),
        tagged_graph("9").visibility(),
        "/repo/b was reverted to the pre-rebuild snapshot"
    );
}

#[test]
fn a_failed_rebuild_leaves_the_cache_untouched() {
    let (walked, other) = (RepoPath::from("/repo/a"), RepoPath::from("/repo/b"));
    let cache = PublishedGraphs::new(GraphCache::default());
    cache
        .graphs
        .lock()
        .unwrap()
        .insert(&other, tagged_graph("7"));
    let ref_visibility = RefVisibilityState::default();
    let rebuild = GraphRebuild::new(activity(), &cache, &ref_visibility);

    let error = tauri::async_runtime::block_on(
        rebuild.rebuild(walked.clone(), || Err(TrunkError::new(Code::IoError, "no"))),
    )
    .unwrap_err();

    assert_eq!(error.code, Code::IoError);
    let cached = cache.graphs.lock().unwrap();
    assert!(cached.get(&walked).is_none());
    assert_eq!(
        cached.get(&other).unwrap().visibility(),
        tagged_graph("7").visibility()
    );
}

#[test]
fn a_capture_the_refs_moved_under_is_not_published() {
    let cache = cache_holding(tagged_graph("0"));
    let visibility = RefVisibilityState::default();
    let (_directory, repo) = capture_repository();
    let before = crate::ref_state::RefState::read(&repo).unwrap();
    repo.reference(
        "refs/heads/late",
        repo.head().unwrap().target().unwrap(),
        false,
        "fixture",
    )
    .unwrap();
    let after = crate::ref_state::RefState::read(&repo).unwrap();
    let kept = tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), &cache, &visibility).rebuild(REPO.clone(), move || {
            Ok(GraphRead::checked(
                two_root_source_with_topic_tip(),
                &before,
                after,
            ))
        }),
    )
    .unwrap();

    assert!(kept.layout().commits.is_empty());
    assert!(cache.snapshot(&REPO).unwrap().layout().commits.is_empty());
}

#[test]
fn refs_that_never_hold_still_leave_the_graph_as_it_was() {
    let (_directory, repo) = capture_repository();
    let previous = tagged_graph("previous");
    let cache = cache_holding(previous.clone());
    let visibility = RefVisibilityState::default();

    tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), &cache, &visibility)
            .rebuild(REPO.clone(), move || read_while_refs_move(repo)),
    )
    .unwrap();

    assert!(cache.snapshot(&REPO).unwrap().same_capture_as(&previous));
}

#[test]
fn input_invalidation_does_not_supersede_a_capture_in_flight() {
    let cache = Arc::new(cache_holding(tagged_graph("before")));
    let running = HeldRebuild::start(&cache, &Arc::default(), two_root_source_with_topic_tip());

    cache.invalidate(&REPO);
    running.finish().unwrap();

    assert_eq!(cache.snapshot(&REPO).unwrap().layout().commits.len(), 2);
}
