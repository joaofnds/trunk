use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use trunk_git::error::Code;

use trunk_git::graph_input::GraphSource;

use super::*;
use crate::repo_path::RepoPath;
use crate::repo_path::fixture::REPO;
use crate::state::fixture::{
    HeldRebuild, activity, cache_holding, cache_of, capture_repository, read_undisturbed,
    refs_of_an_empty_repository, tagged_graph, two_root_source_with_topic_tip,
};
use crate::state::{GraphCache, OpenRepo, PublishedGraphs, RefVisibilityState};

fn publish_now(cache: &PublishedGraphs, graph: GraphSnapshot) {
    let ticket = cache.begin_write(&REPO).unwrap();
    cache
        .graphs
        .lock()
        .unwrap()
        .publish(&REPO, ticket, graph, None)
        .unwrap();
}

#[test]
fn a_newer_publication_survives_an_older_blocked_capture() {
    let cache = Arc::new(PublishedGraphs::new(GraphCache::default()));
    let running = HeldRebuild::start(&cache, &Arc::default(), two_root_source_with_topic_tip());
    let newer = tagged_graph("newer");
    publish_now(&cache, newer.clone());

    let returned = running.finish().unwrap();

    let shown = cache.snapshot(&REPO).unwrap();
    assert!(returned.same_capture_as(&newer));
    assert!(shown.same_capture_as(&newer));
    assert_eq!(shown.visibility(), newer.visibility());
}

#[test]
fn a_closed_session_cannot_be_repopulated_by_a_blocked_capture() {
    let cache = Arc::new(PublishedGraphs::new(GraphCache::default()));
    let running = HeldRebuild::start(&cache, &Arc::default(), GraphSource::default());
    cache.forget(&REPO);

    let error = running.finish().unwrap_err();

    assert_eq!(error.code, Code::NotOpen);
    assert!(cache.snapshot(&REPO).is_none());
}

#[test]
fn a_reopened_session_keeps_its_capture_when_the_old_one_finishes() {
    let cache = Arc::new(PublishedGraphs::new(GraphCache::default()));
    let running = HeldRebuild::start(&cache, &Arc::default(), GraphSource::default());
    cache.forget(&REPO);
    cache.open_session(&REPO);
    let current = tagged_graph("new-session");
    publish_now(&cache, current.clone());

    let error = running.finish().unwrap_err();

    assert_eq!(error.code, Code::NotOpen);
    assert!(cache.snapshot(&REPO).unwrap().same_capture_as(&current));
}

#[test]
fn a_refresh_raced_by_a_local_write_keeps_the_previous_graph() {
    let original = tagged_graph("1");
    let cache = cache_holding(original.clone());
    let ticket = cache.begin_write(&REPO).unwrap().requiring_fresh();
    cache.invalidate(&REPO);
    let visibility = RefVisibilityState::default();

    let result =
        tauri::async_runtime::block_on(GraphRebuild::new(activity(), &cache, &visibility).publish(
            &REPO,
            ticket,
            tagged_graph("2"),
            refs_of_an_empty_repository(),
        ));

    assert_eq!(result.unwrap_err().code, Code::GraphChanged);
    assert!(cache.snapshot(&REPO).unwrap().same_capture_as(&original));
}

fn count_publications(cache: &PublishedGraphs) -> Arc<AtomicUsize> {
    let told = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&told);
    cache.observe_publications(Arc::new(move |_, _| {
        counter.fetch_add(1, Ordering::SeqCst);
    }));

    told
}

fn rebuild(cache: &PublishedGraphs, visibility: &RefVisibilityState) -> GraphSnapshot {
    tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), cache, visibility).rebuild(REPO.clone(), || {
            Ok(read_undisturbed(GraphSource::default()))
        }),
    )
    .unwrap()
}

#[test]
fn every_rebuild_tells_the_publication_observer_of_its_new_history() {
    let cache = PublishedGraphs::new(GraphCache::default());
    let visibility = RefVisibilityState::default();
    let told = count_publications(&cache);

    rebuild(&cache, &visibility);
    rebuild(&cache, &visibility);

    assert_eq!(told.load(Ordering::SeqCst), 2);
}

#[test]
fn a_visibility_toggle_over_the_same_history_tells_no_publication_observer() {
    let cache = PublishedGraphs::new(GraphCache::default());
    let visibility = RefVisibilityState::default();
    let read = rebuild(&cache, &visibility);
    let told = count_publications(&cache);
    let toggled = read.with_visibility(tagged_graph("toggled").visibility().clone());
    let ticket = cache.begin_write(&REPO).unwrap();

    GraphRebuild::new(activity(), &cache, &visibility)
        .publish_relayout(&REPO, toggled.clone(), None, ticket)
        .unwrap();

    assert_eq!(
        cache.snapshot(&REPO).unwrap().visibility(),
        toggled.visibility()
    );
    assert_eq!(told.load(Ordering::SeqCst), 0);
}

#[test]
fn a_worktree_change_over_the_same_history_tells_no_publication_observer() {
    let (directory, repo) = capture_repository();
    let path = RepoPath::from(directory.path().to_str().unwrap());
    let cache = cache_of(repo, &path);
    let told = count_publications(&cache);
    std::fs::write(directory.path().join("untracked.txt"), "new\n").unwrap();
    let session = cache.session_id(&path).unwrap();

    let refreshed = tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), &cache, &RefVisibilityState::default())
            .refresh_worktree_in_session(path, OpenRepo::new(directory.path().to_owned()), session),
    )
    .unwrap();

    assert!(refreshed.worktree_dirty());
    assert_eq!(told.load(Ordering::SeqCst), 0);
}
