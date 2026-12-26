use crate::repo_path::fixture::REPO;
use crate::state::fixture::{cache_of, capture_repository};
use crate::state::graph_cache::PublishedGraph;
use crate::state::published_graphs::PublishedGraphs;

pub(super) fn published_cache() -> (tempfile::TempDir, PublishedGraphs) {
    let (directory, repo) = capture_repository();
    (directory, cache_of(repo, &REPO))
}

pub(super) fn captured_refs_are_known(cache: &PublishedGraphs) -> bool {
    let graphs = cache.graphs.lock().unwrap();
    graphs
        .published(&REPO)
        .and_then(PublishedGraph::captured_refs)
        .is_some()
}
