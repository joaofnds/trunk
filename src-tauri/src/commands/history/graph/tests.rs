use super::super::fixture::cache;
use super::*;
use crate::repo_path::fixture::REPO;

#[test]
fn a_maximum_offset_returns_no_graph_rows() {
    let cache = cache();
    let graph = cache.snapshot(&REPO).unwrap();
    let page = GraphResponse::cached(
        &graph,
        usize::MAX,
        PAGE,
        GraphVersion {
            revision: 1,
            checked: true,
        },
    );

    assert!(page.commits.is_empty());
    assert!(!page.has_more);
}

#[test]
fn a_page_reports_the_publication_it_was_read_from() {
    let cache = cache();
    let graph = cache.snapshot(&REPO).unwrap();
    let version = GraphVersion {
        revision: 3,
        checked: false,
    };

    let page = GraphResponse::cached(&graph, 0, PAGE, version);

    assert_eq!(
        (page.revision, page.checked),
        (version.revision, version.checked)
    );
}
