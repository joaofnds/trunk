use std::sync::Arc;

use super::*;
use crate::state::fixture::{
    HeldRebuild, activity, cache_holding, oid, tagged_graph, two_root_source_with_topic_tip,
};
use crate::state::{CommitCache, GraphCache, RefVisibilityState};

#[test]
fn a_toggle_does_not_overwrite_a_rebuild_that_landed_while_it_relaid_out() {
    let cache = CommitCache::new(GraphCache::default());
    let read = tagged_graph("pre-commit");
    cache.graphs.lock().unwrap().insert("/repo", read.clone());
    let ticket = cache.begin_write("/repo").unwrap();

    // A commit's rebuild replaces the entry with a fresh capture while the toggle's
    // relayout of the stale one is still in flight off-thread.
    let fresher = tagged_graph("post-commit");
    cache
        .graphs
        .lock()
        .unwrap()
        .insert("/repo", fresher.clone());

    let relaid_out = read.with_visibility(tagged_graph("toggled").visibility().clone());
    let visibility = RefVisibilityState::default();
    visibility.set("/repo".to_owned(), fresher.visibility().clone());

    let error = GraphRebuild::new(activity(), &cache, &visibility)
        .publish_relayout("/repo", relaid_out, None, ticket)
        .unwrap_err();

    assert_eq!(error.code, Code::GraphChanged);
    assert_eq!(visibility.get("/repo"), *fresher.visibility());
    assert_eq!(
        cache.snapshot("/repo").unwrap().visibility(),
        fresher.visibility(),
        "the toggle overwrote a rebuild that landed after it read the cache"
    );
}

#[test]
fn a_toggle_writes_its_graph_when_nothing_landed_ahead_of_it() {
    let cache = cache_holding(tagged_graph("pre-toggle"));

    let hidden = tagged_graph("toggled").visibility().clone();
    let session = cache.capture_session("/repo").unwrap();
    let visibility = RefVisibilityState::default();
    let repositories = RepoState(std::sync::Mutex::default());

    let applied = tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), &cache, &visibility).set_visibility_in_session(
            "/repo",
            session,
            hidden.clone(),
            &repositories,
            |graph, _| graph.visibility().clone(),
        ),
    )
    .unwrap();

    assert_eq!(applied, hidden);
    assert_eq!(visibility.get("/repo"), hidden);
    assert_eq!(cache.snapshot("/repo").unwrap().visibility(), &hidden);
}

#[test]
fn a_toggle_from_a_closed_session_cannot_hide_refs_after_reopening() {
    let path = "/repo";
    let cache = CommitCache::new(GraphCache::default());
    let visibility = RefVisibilityState::default();
    let repositories = RepoState(std::sync::Mutex::default());
    let rebuild = GraphRebuild::new(activity(), &cache, &visibility);
    cache.open_session(path);
    let old_session = cache.capture_session(path).unwrap();
    let mut hidden = RefVisibility::default();
    hidden.hidden_refs.insert("refs/heads/topic".to_owned());
    visibility.set(
        path.to_owned(),
        tagged_graph("previous").visibility().clone(),
    );

    cache.forget_with_visibility(path, &visibility);
    cache.open_session(path);
    let (error, graph) = tauri::async_runtime::block_on(async {
        let error = rebuild
            .set_visibility_in_session(path, old_session, hidden, &repositories, |_, _| ())
            .await
            .unwrap_err();
        let graph = rebuild
            .rebuild(path.to_owned(), || Ok(two_root_source_with_topic_tip()))
            .await
            .unwrap();
        (error, graph)
    });

    assert_eq!(error.code, Code::NotOpen);
    assert_eq!(graph.visibility(), &RefVisibility::default());
    assert_eq!(graph.layout().commits.len(), 2);
}

#[test]
fn a_rejected_toggle_without_a_capture_keeps_the_previous_visibility() {
    let path = "/repo";
    let cache = CommitCache::new(GraphCache::default());
    cache.open_session(path);
    let session = cache.capture_session(path).unwrap();
    let visibility = RefVisibilityState::default();
    let repositories = RepoState(std::sync::Mutex::default());
    let rebuild = GraphRebuild::new(activity(), &cache, &visibility);
    let hidden = tagged_graph("toggle").visibility().clone();

    let error = tauri::async_runtime::block_on(rebuild.set_visibility_in_session(
        path,
        session,
        hidden,
        &repositories,
        |_, _| (),
    ))
    .unwrap_err();

    assert_eq!(error.code, Code::NotOpen);
    assert_eq!(visibility.get(path), RefVisibility::default());
}

#[test]
fn a_visibility_change_during_a_blocked_capture_controls_publication() {
    let cache = Arc::new(CommitCache::new(GraphCache::default()));
    let visibility = Arc::new(RefVisibilityState::default());
    let running = HeldRebuild::start(&cache, &visibility, two_root_source_with_topic_tip());
    let mut hidden = RefVisibility::default();
    hidden.hidden_refs.insert("refs/heads/topic".to_owned());
    visibility.set("/repo".to_owned(), hidden.clone());

    let published = running.finish().unwrap();

    assert_eq!(published.visibility(), &hidden);
    assert_eq!(published.layout().commits.len(), 1);
    assert_eq!(published.layout().commits[0].oid, oid(1).to_string());
}
