use std::sync::Arc;
use trunk_git::error::Code;

use trunk_git::graph_input::{GraphSource, RefVisibility};

use super::*;
use crate::state::GraphCache;
use crate::state::fixture::{
    HeldRebuild, activity, cache_holding, capture_repository, oid, read_while_refs_move,
    tagged_graph, two_root_source_with_topic_tip,
};

mod queued;

#[test]
fn a_rebuild_lays_out_under_the_visibility_set_for_the_path() {
    let cache = CommitCache::new(GraphCache::default());
    let ref_visibility = RefVisibilityState::default();
    let mut hidden = RefVisibility::default();
    hidden.hidden_refs.insert("refs/heads/topic".to_owned());
    ref_visibility.set("/repo".to_owned(), hidden.clone());
    let rebuild = GraphRebuild::new(activity(), &cache, &ref_visibility);

    tauri::async_runtime::block_on(
        rebuild.rebuild("/repo".to_owned(), || Ok(two_root_source_with_topic_tip())),
    )
    .unwrap();

    let snapshot = cache.snapshot("/repo").unwrap();
    assert_eq!(snapshot.visibility(), &hidden);
    assert_eq!(
        snapshot.layout().commits.len(),
        1,
        "hiding topic's only ref must drop its unreachable commit from the layout"
    );
    assert_eq!(snapshot.layout().commits[0].oid, oid(1).to_string());
}

#[test]
fn another_repos_graph_refreshed_mid_rebuild_is_not_rolled_back() {
    let cache = Arc::new(CommitCache::new(GraphCache::default()));
    cache
        .graphs
        .lock()
        .unwrap()
        .insert("/repo/b", tagged_graph("1"));
    let ref_visibility = RefVisibilityState::default();
    ref_visibility.set("/repo/a".to_owned(), tagged_graph("1").visibility().clone());
    let rebuild = GraphRebuild::new(activity(), &cache, &ref_visibility);
    let concurrent_cache = Arc::clone(&cache);

    tauri::async_runtime::block_on(rebuild.rebuild("/repo/a".to_owned(), move || {
        concurrent_cache
            .graphs
            .lock()
            .unwrap()
            .insert("/repo/b", tagged_graph("9"));
        Ok(GraphSource::default())
    }))
    .unwrap();

    let cached = cache.graphs.lock().unwrap();
    assert_eq!(
        cached.get("/repo/a").unwrap().visibility(),
        tagged_graph("1").visibility()
    );
    assert_eq!(
        cached.get("/repo/b").unwrap().visibility(),
        tagged_graph("9").visibility(),
        "/repo/b was reverted to the pre-rebuild snapshot"
    );
}

#[test]
fn a_failed_rebuild_leaves_the_cache_untouched() {
    let cache = CommitCache::new(GraphCache::default());
    cache
        .graphs
        .lock()
        .unwrap()
        .insert("/repo/b", tagged_graph("7"));
    let ref_visibility = RefVisibilityState::default();
    let rebuild = GraphRebuild::new(activity(), &cache, &ref_visibility);

    let err = tauri::async_runtime::block_on(
        rebuild.rebuild("/repo/a".to_owned(), || -> Result<GraphSource, _> {
            Err(TrunkError::new(Code::IoError, "no"))
        }),
    )
    .unwrap_err();

    assert_eq!(err.code, Code::IoError);
    let cached = cache.graphs.lock().unwrap();
    assert!(cached.get("/repo/a").is_none());
    assert_eq!(
        cached.get("/repo/b").unwrap().visibility(),
        tagged_graph("7").visibility()
    );
}

#[test]
fn a_superseded_capture_preserves_the_completed_commands_outcome() {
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
    let result = tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), &cache, &visibility).rebuild_carrying(
            "/repo".to_owned(),
            move || {
                Ok((
                    GraphRead::checked(two_root_source_with_topic_tip(), before, after),
                    "commit succeeded",
                ))
            },
        ),
    )
    .unwrap();

    assert_eq!(result.1, "commit succeeded");
    assert!(result.0.layout().commits.is_empty());
    assert!(cache.snapshot("/repo").unwrap().layout().commits.is_empty());
}

#[test]
fn an_unstable_capture_retains_the_graph_after_a_completed_mutation() {
    let (_directory, repo) = capture_repository();
    let previous = tagged_graph("previous");
    let cache = cache_holding(previous.clone());
    let visibility = RefVisibilityState::default();

    let outcome = tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), &cache, &visibility)
            .rebuild_carrying("/repo".to_owned(), move || {
                Ok((read_while_refs_move(repo)?, "committed"))
            }),
    );

    assert_eq!(outcome.unwrap().1, "committed");
    assert!(cache.snapshot("/repo").unwrap().same_capture_as(&previous));
}

#[test]
fn input_invalidation_does_not_supersede_a_capture_in_flight() {
    let cache = Arc::new(cache_holding(tagged_graph("before")));
    let running = HeldRebuild::start(&cache, &Arc::default(), two_root_source_with_topic_tip());

    cache.invalidate("/repo");
    running.finish().unwrap();

    assert_eq!(cache.snapshot("/repo").unwrap().layout().commits.len(), 2);
}
