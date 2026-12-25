use super::*;
use crate::repo_path::fixture::REPO;
use crate::state::fixture::tagged_graph;

#[test]
fn a_checked_refresh_cannot_acknowledge_a_retained_capture() {
    let mut cache = GraphCache::default();
    cache.insert(&REPO, tagged_graph("1"));
    let ticket = cache.begin(&REPO).unwrap().requiring_fresh();

    let retained = cache.retain_current(&REPO, ticket);

    assert_eq!(retained.unwrap_err().code, Code::GraphChanged);
}
