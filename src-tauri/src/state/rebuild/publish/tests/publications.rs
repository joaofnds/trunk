use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use trunk_git::graph_input::{GraphSnapshot, GraphSource};

use crate::repo_path::fixture::REPO;
use crate::state::fixture::{activity, read_undisturbed};
use crate::state::rebuild::GraphRebuild;
use crate::state::{PublishedGraphs, RefVisibilityState};

pub(super) fn publish_now(cache: &PublishedGraphs, graph: GraphSnapshot) {
    let ticket = cache.begin_write(&REPO).unwrap();
    cache
        .graphs
        .lock()
        .unwrap()
        .publish(&REPO, ticket, graph, None)
        .unwrap();
}

pub(super) fn count_publications(cache: &PublishedGraphs) -> Arc<AtomicUsize> {
    let told = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&told);
    cache.observe_publications(Arc::new(move |_, _| {
        counter.fetch_add(1, Ordering::SeqCst);
    }));

    told
}

pub(super) fn rebuild(cache: &PublishedGraphs, visibility: &RefVisibilityState) -> GraphSnapshot {
    tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), cache, visibility).rebuild(REPO.clone(), || {
            Ok(read_undisturbed(GraphSource::default()))
        }),
    )
    .unwrap()
}
