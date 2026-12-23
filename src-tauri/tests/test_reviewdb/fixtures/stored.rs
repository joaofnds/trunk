use trunk_review::channel::Channel;
use trunk_review::reviewdb;
use trunk_review::reviewdb::Store;

pub fn only_review(
    store: &Store,
    canonical: &std::path::Path,
) -> trunk_review::reviewdb::reviews::Review {
    store
        .read(|c| reviewdb::reviews::list(c, canonical))
        .unwrap()
        .pop()
        .expect("expected exactly one review")
}

pub fn only_thread(
    store: &reviewdb::Store,
    canonical: &std::path::Path,
) -> reviewdb::threads::Thread {
    store
        .read(|conn| {
            let review_id = reviewdb::reviews::active(conn, canonical)?.unwrap();
            let mut listed = reviewdb::threads::list_for_review(conn, &review_id, Channel::Human)?;
            Ok(listed.remove(0))
        })
        .unwrap()
}

pub fn thread_count(store: &reviewdb::Store, canonical: &std::path::Path) -> usize {
    store
        .read(|connection| {
            let Some(review_id) = reviewdb::reviews::active(connection, canonical)? else {
                return Ok(0);
            };
            Ok(reviewdb::threads::list_for_review(connection, &review_id, Channel::Human)?.len())
        })
        .unwrap()
}

pub fn seen(store: &reviewdb::Store, thread_id: &str, reply_id: &str) -> bool {
    let by_thread = store
        .read(|c| reviewdb::replies::list_for_threads(c, &[thread_id.to_string()], Channel::Human))
        .unwrap();

    by_thread[thread_id]
        .iter()
        .find(|r| r.id == reply_id)
        .unwrap()
        .seen
}
