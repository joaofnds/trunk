use crate::contents::{StoredReviews, StoredThread};
use crate::reviewdb;
use crate::reviewdb::Store;

pub(crate) fn only_review(
    store: &Store,
    canonical: &std::path::Path,
) -> crate::reviewdb::reviews::Review {
    store
        .read(|c| reviewdb::reviews::list(c, canonical))
        .unwrap()
        .pop()
        .expect("expected exactly one review")
}

pub(crate) fn shown_threads(store: &Store, canonical: &std::path::Path) -> Vec<StoredThread> {
    StoredReviews::read(store, canonical)
        .unwrap()
        .active
        .map(|contents| contents.threads)
        .unwrap_or_default()
}
