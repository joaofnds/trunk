mod published;

use trunk_git::graph_input::RefVisibility;

use crate::repo_path::fixture::REPO;
use published::{captured_refs_are_known, published_cache};

#[test]
fn a_graph_read_after_a_publication_is_checked() {
    let (_directory, cache) = published_cache();

    let shown = cache.versioned(&REPO).unwrap();

    assert!(shown.is_current);
}

#[test]
fn a_graph_read_after_a_local_invalidation_is_unchecked() {
    let (_directory, cache) = published_cache();

    cache.invalidate(&REPO);
    let shown = cache.versioned(&REPO).unwrap();

    assert!(!shown.is_current);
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
