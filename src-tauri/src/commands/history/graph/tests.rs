use super::super::fixture::cache;
use super::*;
use crate::repo_path::fixture::REPO;

#[test]
fn a_maximum_offset_returns_no_graph_rows() {
    let cache = cache();

    let page = GraphResponse::cached(&cache.versioned(&REPO).unwrap(), usize::MAX, PAGE);

    assert!(page.commits.is_empty());
    assert!(!page.has_more);
}

#[test]
fn a_page_reports_the_publication_it_was_read_from() {
    let cache = cache();
    let shown = VersionedGraph {
        revision: GraphRevision::numbered(3),
        is_current: false,
        ..cache.versioned(&REPO).unwrap()
    };

    let page = GraphResponse::cached(&shown, 0, PAGE);

    assert_eq!(
        (page.revision, page.is_current),
        (GraphRevision::numbered(3), false)
    );
}
