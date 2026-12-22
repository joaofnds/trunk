use super::*;
use crate::state::fixture::tagged_graph;

#[test]
fn a_checked_refresh_cannot_acknowledge_a_retained_capture() {
    let mut cache = GraphCache::default();
    cache.insert("/repo", tagged_graph("1"));
    let ticket = cache.begin("/repo").unwrap().requiring_fresh();

    let retained = cache.retain_current("/repo", ticket);

    assert_eq!(retained.unwrap_err().code, Code::GraphChanged);
}
