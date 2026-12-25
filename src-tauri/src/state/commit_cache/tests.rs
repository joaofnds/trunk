use trunk_git::graph_input::RefVisibility;

use super::*;
use crate::repo_path::fixture::REPO;
use crate::state::fixture::{cache_of, capture_repository};
use crate::state::graph_cache::PublishedGraph;

fn published_cache() -> (tempfile::TempDir, CommitCache) {
    let (directory, repo) = capture_repository();
    (directory, cache_of(repo, &REPO))
}

fn captured_refs_are_known(cache: &CommitCache) -> bool {
    let graphs = cache.graphs.lock().unwrap();
    graphs
        .published(&REPO)
        .and_then(PublishedGraph::captured_refs)
        .is_some()
}

#[test]
fn a_graph_read_after_a_publication_is_checked() {
    let (_directory, cache) = published_cache();

    let version = cache.read_versioned(&REPO, None, |_, version| version);

    assert!(version.unwrap().checked);
}

#[test]
fn a_graph_read_after_a_local_invalidation_is_unchecked() {
    let (_directory, cache) = published_cache();

    cache.invalidate(&REPO);
    let version = cache.read_versioned(&REPO, None, |_, version| version);

    assert!(!version.unwrap().checked);
}

#[test]
fn a_local_invalidation_withdraws_a_commands_checked_revision() {
    let (_directory, cache) = published_cache();
    assert!(cache.checked_revision(&REPO).is_some());

    cache.invalidate(&REPO);

    assert_eq!(cache.checked_revision(&REPO), None);
    assert!(captured_refs_are_known(&cache));
}

#[test]
fn a_visibility_publication_keeps_history_identity_without_acknowledging_old_status() {
    let (_directory, cache) = published_cache();
    let graph = cache.snapshot(&REPO).unwrap();
    cache.invalidate(&REPO);
    let mut hidden = RefVisibility::default();
    hidden.hidden_refs.insert("refs/heads/absent".into());
    let ticket = cache.begin_write(&REPO).unwrap();

    cache
        .graphs
        .lock()
        .unwrap()
        .publish(&REPO, ticket, graph.with_visibility(hidden), None)
        .unwrap();

    assert_eq!(cache.checked_revision(&REPO), None);
    assert!(captured_refs_are_known(&cache));
}
