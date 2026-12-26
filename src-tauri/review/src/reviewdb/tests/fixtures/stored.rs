use crate::channel::Channel;
use crate::contents::{StoredReviews, StoredThread};
use crate::reviewdb;
use crate::reviewdb::Store;
use crate::reviewdb::ids::{ReplyId, ThreadId};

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

pub(crate) fn seen(store: &reviewdb::Store, thread_id: &ThreadId, reply_id: &ReplyId) -> bool {
    let by_thread = store
        .read(|c| {
            reviewdb::replies::list_for_threads(c, std::slice::from_ref(thread_id), Channel::Human)
        })
        .unwrap();

    by_thread[thread_id]
        .iter()
        .find(|r| r.id == *reply_id)
        .unwrap()
        .seen
}
